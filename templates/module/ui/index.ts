import type { ModuleUi } from "@ossiframe/ui";
import { {{type_name}}Page } from "./{{type_name}}Page";
/** UI of the local `{{module_id}}` module. This folder is yours; the CLI never changes it again. */
export const moduleUi: ModuleUi = {
  id: "{{module_id}}",
  title: "{{module_name}}",
  Page: {{type_name}}Page,
};
