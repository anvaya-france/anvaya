import { bootstrapApplication } from "@angular/platform-browser";

import { AppComponent } from "./app/app.component";
import { appConfig } from "./app/app.config";

/** Démarre l'application, une fois la langue chargée (`src/main.ts`). */
export const demarrer = () => bootstrapApplication(AppComponent, appConfig);
