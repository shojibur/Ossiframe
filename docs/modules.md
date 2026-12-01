# Modules

A module is a trusted Rust crate, with an optional UI folder, that an app registers at compile time. It depends only on Core and the modules its manifest names ([Architecture](./architecture.md#modules)).

## Recipes

Each recipe combines existing modules and generates an app with `ossiframe-cli` from an Ossiframe checkout ([Getting started](./getting-started.md)). Modules that run commands as root, open a shell, move files or forward ports need an [opt-in flag](#opt-in-modules-in-generated-apps). **Modules** shows the least verified module's status from [Compatibility](./compatibility.md); **As generated** shows whether an app from the recipe has run on a server.

<RecipeGallery />

## Capabilities

<div class="ossi-provides">

| The hard part | What Ossiframe already does | Details |
| ------------- | --------------------------- | ------- |
| SSH and host keys | SSH key login (password login is implemented but not verified). The host key is checked during the key exchange: an unknown or changed key stops the connection before any credential or command is sent, until you trust it. | [Host keys](./security.md#host-keys) |
| Credentials | Keeps passwords, key passphrases and AI keys in the OS keychain, never in the database, logs or IPC responses. The macOS login keychain is the only backend so far. The server form lists the private keys it finds in `~/.ssh` by file name. | [Credentials](./security.md#credentials) |
| Running commands safely | A command is a program, fixed arguments, a privilege and a timeout. Core quotes every word, sends secrets over stdin and not on the command line, and returns bounded, redacted output. | [Request path](./architecture.md#request-path) |
| Privilege | Commands run as the SSH user, as root through `sudo -n`, or as a named user. A read-only app gets an executor that refuses everything except the SSH user. Privileged operation management comes only from the opt-in `ubuntu-provisioning` and `app-deploy` modules. | [Doctor guarantees](./security.md#doctor-guarantees) |
| Safe changes | Operation states, approval of a plan before it runs, locking, and an "unknown outcome" state that is never retried automatically. The provisioning and deployment modules use it. | [Operation engine](./architecture.md#operation-engine) |
| Storage | SQLite for server profiles, pinned host keys and operation history, with migrations. | [Storage](./architecture.md#storage) |
| Desktop shell and UI | One component, `ServerWorkspace`, gives a server list, the add and edit form, host key and credential dialogs, navigation built from your module pages, and light and dark themes. The shared UI also has tables, dialogs, badges, meters and charts. | [Module UI composition](./architecture.md#module-ui-composition) |
| Tauri wiring | Typed IPC wrappers, a strict content security policy and minimal capabilities. The generator writes each app's command list and capability file from the modules you choose. | [Trust boundaries](./security.md#trust-boundaries) |
| Project generator | `ossiframe-cli` creates an app, adds and removes modules, resolves their dependencies, and keeps privileged modules out of the build unless you pass their flag. | [CLI reference](./cli.md) |
| An AI assistant | Optional and bring-your-own-key, with consent before anything is sent and redaction of what is. Not verified against a provider yet. | [AI assistant data flow](./security.md#ai-assistant-data-flow-optional) |

</div>

## Custom modules

Ideas, not recipes: none is implemented, and each needs a module you write. Start with `ossiframe-cli new-module <project> --id <id> --name "<Name>"` and read [Custom modules](./custom-modules.md) for the contract and safety rules. Build read-only operations first; anything that changes a server needs its own opt-in flag and review.

<ConceptList />

### First-module ideas

Each needs one or two read-only operations and a page; whether the SSH user can read the data depends on the server. The `ports` example module (`examples/custom-module`) is a complete read-only module to copy, and `--with-example-module` adds it to a generated app.

<ConceptList source="ideas" />

## Module catalog

<!--@include: ./developer-guide.md#module-catalog-->

## Opt-in modules in generated apps

<!--@include: ./developer-guide.md#opt-in-modules-in-generated-apps-->
