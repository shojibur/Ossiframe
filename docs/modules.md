# Modules

A module is a trusted Rust crate that an app registers at compile time, with an optional UI folder. Modules depend only on Core and on the modules their manifest names. How modules fit into the layers is in [Architecture](./architecture.md#modules).

## What can you build with Ossiframe?

Each recipe below is a combination of modules that exist today. Its command generates an app with `ossiframe-cli`, from an Ossiframe checkout ([Getting started](./getting-started.md) sets one up). A recipe is only as verified as its modules: the status words are the ones in [Compatibility](./compatibility.md), and most live checks are still open ([Known limitations](./known-limitations.md)). An opt-in flag switches on a module that runs commands as root, opens a shell, moves files or forwards ports. An app generated without the flag cannot include that module ([opt-in modules](#opt-in-modules-in-generated-apps)).

Each card shows two kinds of verification, and they are not the same. **Modules** is the status of the recipe's least verified module, taken from [Compatibility](./compatibility.md). **As generated** is whether an app generated from this recipe has run on a server. None has: the one generated app that ran on a real server had `linux-inventory` and the example `ports` module, not one of these recipes ([S02](./verification/s02-modules-and-generator.md)). Every command below is checked against the real generator in both modes, which shows that it generates a project, not that the app works.

Select a recipe to choose a generation mode, preview the result with a dry run, and copy the commands to generate and launch the app. If nothing here fits, follow the [custom module tutorial](./custom-modules.md).

<RecipeGallery />

## What Ossiframe already does for you

A server tool needs more than a list of commands. Most of the work is in the parts below. They are written and tested in this repository, and Doctor, Deploy and every generated app share them, so a new idea starts from them and does not rebuild them.

<div class="ossi-compare">
<div class="ossi-compare-col">
<p class="ossi-compare-title">From scratch</p>
<p class="ossi-compare-lead">Before your idea, you build and test:</p>
<ul>
<li>An SSH client with host key pinning</li>
<li>Credential storage in the keychain</li>
<li>Safe command building, quoting and privilege handling</li>
<li>Output limits and redaction</li>
<li>Plans, approval and recovery for server changes</li>
<li>A server list, forms, dialogs and themes</li>
<li>Tauri permissions and a strict content security policy</li>
<li>A project generator</li>
</ul>
</div>
<div class="ossi-compare-col ossi-compare-with">
<p class="ossi-compare-title">With Ossiframe</p>
<p class="ossi-compare-lead">Those parts are already built and shared. You:</p>
<ol>
<li>Run <code>ossiframe-cli new</code> and choose modules.</li>
<li>Write fixed commands and a parser in Rust.</li>
<li>Shape a page in React.</li>
</ol>
<p class="ossi-compare-foot">A starting module is 77 lines of Rust and a 43-line page.</p>
</div>
</div>

<div class="ossi-provides">

| The hard part | What Ossiframe already does | Details |
| ------------- | --------------------------- | ------- |
| SSH and host keys | Connects with SSH keys (password login is implemented but not verified). The first connection shows the fingerprint and sends nothing until you trust it, and a changed key blocks the connection before any credential is sent. | [Host keys](./security.md#host-keys) |
| Credentials | Keeps passwords, key passphrases and AI keys in the OS keychain, never in the database, logs or IPC responses. The macOS login keychain is the only backend so far. The server form lists the private keys it finds in `~/.ssh` by file name. | [Credentials](./security.md#credentials) |
| Running commands safely | A command is a program, fixed arguments, a privilege and a timeout. Core quotes every word, sends secrets over stdin and not on the command line, and returns bounded, redacted output. | [Request path](./architecture.md#request-path) |
| Privilege | Commands run as the SSH user, as root through `sudo -n`, or as a named user. A read-only app gets an executor that refuses everything except the SSH user. | [Doctor guarantees](./security.md#doctor-guarantees) |
| Safe changes | Operation states, approval of a plan before it runs, locking, and an "unknown outcome" state that is never retried automatically. The provisioning and deployment modules use it. | [Operation engine](./architecture.md#operation-engine) |
| Storage | SQLite for server profiles, pinned host keys and operation history, with migrations. | [Storage](./architecture.md#storage) |
| Desktop shell and UI | One component, `ServerWorkspace`, gives a server list, the add and edit form, host key and credential dialogs, navigation built from your module pages, and light and dark themes. The shared UI also has tables, dialogs, badges, meters and charts. | [Module UI composition](./architecture.md#module-ui-composition) |
| Tauri wiring | Typed IPC wrappers, a strict content security policy and minimal capabilities. The generator writes each app's command list and capability file from the modules you choose. | [Trust boundaries](./security.md#trust-boundaries) |
| Project generator | `ossiframe-cli` creates an app, adds and removes modules, resolves their dependencies, and keeps privileged modules out of the build unless you pass their flag. | [CLI reference](./cli.md) |
| An AI assistant | Optional and bring-your-own-key, with consent before anything is sent and redaction of what is. Not verified against a provider yet. | [AI copilot data flow](./security.md#ai-copilot-data-flow-optional) |

</div>

What is left to write for a new idea is small. The module that `ossiframe-cli new-module` generates is 77 lines of Rust, including its test, and a page of 43 lines. It already runs a fixed command, parses the output and shows it. You replace the command and the parser, and shape the page. Code that runs is not the same as verified: [Compatibility](./compatibility.md) says what has run on a real server.

## Extend with custom modules

These are ideas, not recipes. None of them is implemented or verified, and each needs a module you write. They show how far the same foundation can reach, and which existing recipe each could start from. Start a module with `ossiframe-cli new-module <project> --id <id> --name "<Name>"`, and read [Custom modules](./custom-modules.md) for the contract and the safety rules. Read-only operations first; anything that changes a server needs its own opt-in flag and review.

<ConceptList />

### Smaller ideas for a first module

These need one or two read-only operations and a page. They are ideas too: none exists today, and whether the SSH user can read the data is a question for each server. Each was checked against the existing modules. Linux audit already reports pending security updates, how old the update data is and whether a reboot is required, so those are not ideas here, and the first idea adds only what it lacks. The `ports` example module (`examples/custom-module` in the repository) is a complete read-only module you can copy, and `--with-example-module` includes it in a generated app.

<ConceptList source="ideas" />

## Module catalog

<!--@include: ./developer-guide.md#module-catalog-->

## Opt-in modules in generated apps

<!--@include: ./developer-guide.md#opt-in-modules-in-generated-apps-->
