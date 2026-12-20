import { formatDate, registerLocaleData } from "@angular/common";
import localeEnGb from "@angular/common/locales/en-GB";
import localeEs from "@angular/common/locales/es";
import localeFr from "@angular/common/locales/fr";
import { ChangeDetectionStrategy, Component, input } from "@angular/core";
import { TestBed } from "@angular/core/testing";
import { clearTranslations, loadTranslations, ɵcomputeMsgId, ɵparseMessage } from "@angular/localize";

import { depuisUnites, versUnites } from "../calcul/calcul";
import { activerPseudoLangue } from "./chargement";
import { DateAppPipe, FormatDate, formaterDate } from "./dates";
import { LANGUES, definirLangueCourante, infoLangue, localeCourante, versLangue } from "./langue";
import { formaterEuros, formaterNombre, versDecimaleLocale, versPointDecimal } from "./nombres";
import { selonNombre } from "./pluriel";

// Formats des trois langues, comme dans app.config.ts.
registerLocaleData(localeFr);
registerLocaleData(localeEnGb);
registerLocaleData(localeEs);

// Trois composants au même gabarit : un gabarit lit ses traductions à son premier affichage,
// chaque essai a donc le sien.
const GABARIT = `<p class="salut" i18n>Bonjour {{ nom() }}</p>
<p class="compte" i18n>{n(), plural, =0 {Aucune facture} one {{{ n() }} facture} other {{{ n() }} factures}}</p>`;

@Component({ selector: "app-essai-source", template: GABARIT, changeDetection: ChangeDetectionStrategy.OnPush })
class EssaiSource {
  readonly nom = input("Léa");
  readonly n = input(0);
}

@Component({ selector: "app-essai-traduit", template: GABARIT, changeDetection: ChangeDetectionStrategy.OnPush })
class EssaiTraduit {
  readonly nom = input("Léa");
  readonly n = input(0);
}

@Component({ selector: "app-essai-pseudo", template: GABARIT, changeDetection: ChangeDetectionStrategy.OnPush })
class EssaiPseudo {
  readonly nom = input("Léa");
  readonly n = input(0);
}

function afficher<T>(type: new () => T, n: number): HTMLElement {
  const fixture = TestBed.createComponent(type);
  fixture.componentRef.setInput("n", n);
  fixture.detectChanges();
  return fixture.nativeElement as HTMLElement;
}

const texte = (el: HTMLElement, selecteur: string) => el.querySelector(selecteur)?.textContent?.trim();

describe("traduction à l'exécution ($localize)", () => {
  afterEach(() => {
    clearTranslations();
    definirLangueCourante("fr");
  });

  it("traduit un gabarit compilé, ICU compris, avec les identifiants de l'extraction", () => {
    // 1. Les messages du gabarit, tels qu'ils arrivent à $localize (texte source et identifiant).
    const vus = new Map<string, string>();
    $localize.translate = (parts, substitutions) => {
      const message = ɵparseMessage(parts, substitutions);
      vus.set(message.id, message.text);
      return [parts, substitutions];
    };
    const source = afficher(EssaiSource, 3);
    expect(texte(source, ".salut")).toBe("Bonjour Léa");
    expect(texte(source, ".compte")).toBe("3 factures");
    expect([...vus.values()]).toContain("Bonjour {$INTERPOLATION}");

    // 2. Leurs traductions, chargées comme au démarrage (src/main.ts).
    const traductions: Record<string, string> = {};
    for (const [id, message] of vus) {
      traductions[id] = message
        .replace("Bonjour", "Hello")
        .replace("Aucune facture", "No invoices")
        .replace("factures", "invoices")
        .replace("facture", "invoice");
    }
    clearTranslations();
    loadTranslations(traductions);
    for (const [n, attendu] of [[0, "No invoices"], [1, "1 invoice"], [5, "5 invoices"]] as const) {
      const traduit = afficher(EssaiTraduit, n);
      expect(texte(traduit, ".salut")).toBe("Hello Léa");
      expect(texte(traduit, ".compte")).toBe(attendu);
    }
  });

  it("traduit un $localize du code, avec ses valeurs nommées", () => {
    loadTranslations({ [ɵcomputeMsgId("À traiter ({$nombre} sujets)", "")]: "To do ({$nombre} items)" });
    const n = 3;
    expect($localize`À traiter (${n}:nombre: sujets)`).toBe("To do (3 items)");
    // Sans traduction : le français.
    expect($localize`Texte sans traduction`).toBe("Texte sans traduction");
  });

  it("pseudo-langue : encadre les messages, laisse les ICU lisibles", () => {
    activerPseudoLangue();
    const n = 2;
    expect($localize`:Avec une description:Enregistrer ${n}:nombre: lignes`).toMatch(/^⟦Enregistrer 2 lignes·+⟧$/);
    const pseudo = afficher(EssaiPseudo, 2);
    expect(texte(pseudo, ".salut")).toMatch(/^⟦Bonjour Léa·+⟧$/);
    // ICU : le texte du cas choisi, encadré ; la valeur (2) reste en place.
    expect(texte(pseudo, ".compte")).toMatch(/^⟦2 factures·+⟧$/);
  });
});

describe("langues", () => {
  afterEach(() => definirLangueCourante("fr"));

  it("ramène un code à une langue d'anvaya", () => {
    expect(versLangue("fr-FR")).toBe("fr");
    expect(versLangue("en")).toBe("en-GB");
    expect(versLangue("en_US")).toBe("en-GB");
    expect(versLangue("es-MX")).toBe("es-ES");
    expect(versLangue("de")).toBeNull();
    expect(versLangue(null)).toBeNull();
    expect(versLangue("qps")).toBeNull();
    expect(versLangue("qps", true)).toBe("qps");
  });

  it("donne la locale des formats", () => {
    expect(localeCourante()).toBe("fr-FR");
    definirLangueCourante("en-GB");
    expect(localeCourante()).toBe("en-GB");
    definirLangueCourante("qps");
    expect(localeCourante()).toBe("fr-FR");
  });

  it("propose pour les documents les trois langues, jamais la pseudo-langue", () => {
    // Mêmes codes que la contrainte CHECK des colonnes `langue` (migration 0043).
    expect(LANGUES.map((l) => l.code)).toEqual(["fr", "en-GB", "es-ES"]);
    expect(LANGUES.map((l) => l.nom)).toEqual(["Français", "English", "Español"]);
  });

  it("choisit la forme du pluriel selon la langue", () => {
    const formes = (n: number) => selonNombre(n, { one: `${n} sujet`, other: `${n} sujets` });
    // En français, 0 et 1 sont au singulier.
    expect([0, 1, 2].map(formes)).toEqual(["0 sujet", "1 sujet", "2 sujets"]);
    definirLangueCourante("en-GB");
    expect([0, 1, 2].map(formes)).toEqual(["0 sujets", "1 sujet", "2 sujets"]);
    definirLangueCourante("es-ES");
    expect([0, 1, 2].map(formes)).toEqual(["0 sujets", "1 sujet", "2 sujets"]);
  });
});

describe("nombres selon la langue", () => {
  afterEach(() => definirLangueCourante("fr"));

  it("lit un nombre tapé en français (comme avant) et en espagnol", () => {
    for (const langue of ["fr", "es-ES"] as const) {
      definirLangueCourante(langue);
      expect(versPointDecimal("12,5")).toBe("12.5");
      expect(versPointDecimal("12.5")).toBe("12.5");
      expect(versPointDecimal("1234")).toBe("1234");
      expect(versPointDecimal("1.234,56")).toBe("1234.56");
      expect(versPointDecimal("1,234")).toBe("1.234");
      // Pas un nombre : laissé invalide pour l'appelant.
      expect(versPointDecimal("1.5,3")).toBe("1.5.3");
    }
  });

  it("lit un nombre tapé en anglais, milliers compris", () => {
    definirLangueCourante("en-GB");
    expect(versPointDecimal("12.5")).toBe("12.5");
    expect(versPointDecimal("1,234")).toBe("1234");
    expect(versPointDecimal("-12,345,678")).toBe("-12345678");
    expect(versPointDecimal("1,234.56")).toBe("1234.56");
    // Une virgule qui ne sépare pas des milliers reste une marque décimale.
    expect(versPointDecimal("12,5")).toBe("12.5");
    expect(versPointDecimal("0,500")).toBe("0.500");
  });

  it("convertit les unités saisies et les réécrit dans la langue", () => {
    expect(versUnites("12,5", 3)).toBe(12500);
    expect(depuisUnites(12500, 3)).toBe("12,5");
    definirLangueCourante("en-GB");
    expect(versUnites("1,234.5", 2)).toBe(123450);
    expect(versUnites("12.5", 3)).toBe(12500);
    expect(depuisUnites(12500, 3)).toBe("12.5");
    expect(versDecimaleLocale("5.5")).toBe("5.5");
  });

  it("écrit les montants en euros dans chaque langue", () => {
    const sansEspace = (t: string) => t.replace(/[\u00a0\u202f]/g, " ");
    expect(sansEspace(formaterEuros(1234.5))).toBe("1 234,50 €");
    expect(sansEspace(formaterNombre(1234.5, { maximumFractionDigits: 2 }))).toBe("1 234,5");
    definirLangueCourante("en-GB");
    expect(formaterEuros(1234.5)).toBe("€1,234.50");
    definirLangueCourante("es-ES");
    expect(sansEspace(formaterEuros(12345.5))).toBe("12.345,50 €");
  });
});

describe("dates selon la langue", () => {
  afterEach(() => definirLangueCourante("fr"));
  const d = new Date(2026, 11, 1, 9, 5);

  it("garde exactement les formats français d'avant", () => {
    const anciens: [FormatDate, string][] = [
      ["courte", "dd/MM/y"],
      ["courteHeure", "dd/MM/y HH:mm"],
      ["moyenne", "d MMM y"],
      ["moyenneHeure", "d MMM y, HH:mm"],
      ["longue", "d MMMM y"],
      ["longueHeure", "d MMMM y 'à' HH:mm"],
      ["longueJour", "EEEE d MMMM y"],
      ["longueJourHeure", "EEEE d MMMM y 'à' HH:mm"],
    ];
    for (const [nom, motif] of anciens) expect(formaterDate(d, nom)).toBe(formatDate(d, motif, "fr-FR"));
    expect(formaterDate(d, "longueHeure")).toBe("1 décembre 2026 à 09:05");
  });

  it("suit l'ordre et les mots de l'anglais et de l'espagnol", () => {
    definirLangueCourante("en-GB");
    expect(formaterDate(d, "courte")).toBe("01/12/2026");
    expect(formaterDate(d, "longueHeure")).toBe("1 December 2026 at 09:05");
    definirLangueCourante("es-ES");
    expect(formaterDate(d, "longue")).toBe("1 de diciembre de 2026");
    expect(formaterDate(d, "longueJour")).toBe("martes, 1 de diciembre de 2026");
  });

  it("le pipe dateApp rend null pour une date absente", () => {
    const pipe = new DateAppPipe();
    expect(pipe.transform(null)).toBeNull();
    expect(pipe.transform("")).toBeNull();
    expect(pipe.transform("2026-12-01")).toBe("01/12/2026");
  });
});
