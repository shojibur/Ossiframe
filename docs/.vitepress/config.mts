import { existsSync, statSync } from "node:fs";
import { dirname, join, normalize, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { defineConfig } from "vitepress";
import type MarkdownIt from "markdown-it";

const REPO = "https://github.com/shojibur/Ossiframe";
const docsDir = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const repoDir = resolve(docsDir, "..");

/**
 * Pages kept in the repository but not published on the site: the GitHub docs index (the home page
 * replaces it), implementation notes, the release-notes template and the per-spec verification
 * evidence. Links to them point to GitHub instead.
 */
const srcExclude = ["README.md", "knowledge-base/**", "release-notes.md", "verification/**"];

/** Full guides whose sections also appear as topic pages. They stay published but out of search. */
const searchSkip = new Set(["developer-guide.md", "user-guide.md", "install.md"]);

function isExcluded(rel: string): boolean {
  return (
    rel === "README.md" ||
    rel === "release-notes.md" ||
    rel.startsWith("knowledge-base/") ||
    rel.startsWith("verification/")
  );
}

/**
 * Topic pages are assembled from sections of the full guides. An in-page link inside such a section
 * (for example `#custom-module-tutorial`) points at a heading that lives on another topic page.
 */
const topicPages = new Set([
  "getting-started.md",
  "modules.md",
  "cli.md",
  "custom-modules.md",
  "doctor.md",
  "deploy.md",
  "downloads.md",
]);
const sectionHome: Record<string, string> = {
  onboarding: "/getting-started",
  prerequisites: "/getting-started#prerequisites",
  "module-catalog": "/modules",
  "opt-in-modules-in-generated-apps": "/modules#opt-in-modules-in-generated-apps",
  "cli-reference": "/cli",
  "custom-module-tutorial": "/custom-modules#tutorial",
  "module-ui-contract": "/custom-modules#module-ui-contract",
  "core-contract-reference": "/custom-modules#core-contract-reference",
  "local-mode-and-standalone-mode": "/custom-modules#local-mode-and-standalone-mode",
  "continuous-integration": "/developer-guide#continuous-integration",
};

/**
 * The Markdown in docs/ is written for GitHub, so it links to repository files (../SECURITY.md,
 * code paths, folders). Rewrite every relative link that leaves the site, or targets an
 * unpublished page or a folder, to its GitHub URL. Links between published pages stay relative.
 */
function repositoryLinks(md: MarkdownIt) {
  md.core.ruler.after("inline", "ossiframe-repo-links", (state) => {
    const page = (state.env as { relativePath?: string }).relativePath;
    if (!page) return;
    const pageDir = dirname(join(docsDir, page));
    for (const block of state.tokens) {
      for (const t of block.children ?? []) {
        if (t.type !== "link_open") continue;
        const href = t.attrGet("href");
        if (href?.startsWith("#") && topicPages.has(page) && sectionHome[href.slice(1)]) {
          t.attrSet("href", sectionHome[href.slice(1)]);
          continue;
        }
        if (!href || /^[a-z]+:/i.test(href) || href.startsWith("#") || href.startsWith("/")) continue;
        const [path, hash = ""] = href.split("#");
        if (!path) continue;
        const target = normalize(resolve(pageDir, decodeURI(path)));
        const relRepo = relative(repoDir, target).split("\\").join("/");
        const relDocs = relative(docsDir, target).split("\\").join("/");
        const outside = relDocs.startsWith("..");
        const isDir = existsSync(target) && statSync(target).isDirectory();
        const hasIndex =
          isDir && (existsSync(join(target, "index.md")) || existsSync(join(target, "README.md")));
        if (outside || isExcluded(relDocs) || (isDir && !hasIndex)) {
          const kind = isDir ? "tree" : "blob";
          t.attrSet("href", `${REPO}/${kind}/main/${relRepo}${hash ? `#${hash}` : ""}`);
        } else if (/(^|\/)README\.md$/.test(path)) {
          // A folder README is published as that folder's index page (see `rewrites`).
          t.attrSet("href", path.replace(/README\.md$/, "") + (hash ? `#${hash}` : ""));
        }
      }
    }
  });
}

/** Mermaid fences become a client component, so diagrams render in both themes. */
function mermaidFences(md: MarkdownIt) {
  const fence = md.renderer.rules.fence!;
  md.renderer.rules.fence = (tokens, idx, options, env, self) => {
    const t = tokens[idx];
    if (t.info.trim() === "mermaid") {
      return `<ClientOnly><Mermaid code="${encodeURIComponent(t.content)}" /></ClientOnly>`;
    }
    return fence(tokens, idx, options, env, self);
  };
}

export default defineConfig({
  title: "Ossiframe",
  description:
    "Open-source, local-first framework for desktop apps that manage Linux servers over SSH.",
  lang: "en-US",
  base: "/Ossiframe/",
  cleanUrls: true,
  srcExclude,
  rewrites: { "decisions/README.md": "decisions/index.md" },
  head: [
    ["link", { rel: "icon", type: "image/png", href: "/Ossiframe/favicon.png" }],
    ["meta", { name: "theme-color", content: "#4f5bd5" }],
    ["meta", { property: "og:title", content: "Ossiframe" }],
    ["meta", { property: "og:description", content: "One foundation. Endless infrastructure tools." }],
  ],
  markdown: {
    theme: { light: "github-light", dark: "github-dark" },
    config(md) {
      repositoryLinks(md);
      mermaidFences(md);
    },
  },
  themeConfig: {
    logo: { src: "/brand/ossiframe.png", alt: "" },
    nav: [
      { text: "Guide", link: "/getting-started", activeMatch: "^/(getting-started|downloads|install|architecture)" },
      { text: "Apps", link: "/doctor", activeMatch: "^/(doctor|deploy|user-guide)" },
      { text: "Build", link: "/modules", activeMatch: "^/(build-your-app|modules|cli|custom-modules|developer-guide|design-system)" },
      { text: "Security", link: "/security", activeMatch: "^/(security|known-limitations|compatibility)" },
      { text: "Downloads", link: "/downloads" },
    ],
    sidebar: [
      {
        text: "Introduction",
        items: [
          { text: "Getting started", link: "/getting-started" },
          { text: "Downloads", link: "/downloads" },
          { text: "Architecture", link: "/architecture" },
        ],
      },
      {
        text: "Applications",
        items: [
          { text: "Ossiframe Doctor", link: "/doctor" },
          { text: "Ossiframe Deploy", link: "/deploy" },
          { text: "Full user guide", link: "/user-guide" },
        ],
      },
      {
        text: "Build with Ossiframe",
        items: [
          { text: "Build your own app", link: "/build-your-app" },
          { text: "Modules", link: "/modules" },
          { text: "CLI reference", link: "/cli" },
          { text: "Custom modules", link: "/custom-modules" },
          { text: "Design system", link: "/design-system" },
          { text: "Full developer guide", link: "/developer-guide" },
          { text: "Contributing", link: "/contributing" },
        ],
      },
      {
        text: "Trust",
        items: [
          { text: "Security", link: "/security" },
          { text: "Known limitations", link: "/known-limitations" },
          { text: "Compatibility", link: "/compatibility" },
          { text: "Verification records", link: `${REPO}/tree/main/docs/verification` },
        ],
      },
      {
        text: "Project",
        collapsed: true,
        items: [
          { text: "Roadmap", link: "/roadmap" },
          { text: "Vision", link: "/product/vision" },
          { text: "Requirements", link: "/product/requirements" },
          { text: "Decisions", link: "/decisions/" },
          { text: "Release process", link: "/release" },
        ],
      },
    ],
    socialLinks: [{ icon: "github", link: REPO }],
    search: {
      provider: "local",
      options: {
        _render(src, env, md) {
          if (searchSkip.has(env.relativePath)) return "";
          return md.render(src, env);
        },
      },
    },
    editLink: {
      // `filePath` is the source file, so rewritten pages (decisions/README.md) link to the right file.
      // The function is serialized to the client, so it cannot use module constants.
      pattern: ({ filePath }) => `https://github.com/shojibur/Ossiframe/edit/main/docs/${filePath}`,
      text: "Edit this page on GitHub",
    },
    outline: { level: [2, 3] },
    footer: {
      message: "Released under the MIT License.",
      copyright: "© 2026 Ossiframe contributors",
    },
  },
});
