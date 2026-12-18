import { registerLocaleData } from "@angular/common";
import localeEnGb from "@angular/common/locales/en-GB";
import localeEs from "@angular/common/locales/es";
import localeFr from "@angular/common/locales/fr";
import {
  ApplicationConfig,
  DEFAULT_CURRENCY_CODE,
  LOCALE_ID,
  provideBrowserGlobalErrorListeners,
} from "@angular/core";
import { provideRouter } from "@angular/router";

import { routes } from "./app.routes";
import { localeCourante } from "./core/i18n/langue";

registerLocaleData(localeFr);
registerLocaleData(localeEnGb);
registerLocaleData(localeEs);

export const appConfig: ApplicationConfig = {
  providers: [
    provideBrowserGlobalErrorListeners(),
    provideRouter(routes),
    // Formats de la langue de l'interface (docs/i18n.md) ; l'euro dans toutes les langues.
    { provide: LOCALE_ID, useFactory: localeCourante },
    { provide: DEFAULT_CURRENCY_CODE, useValue: "EUR" },
  ],
};
