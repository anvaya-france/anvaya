import { ChangeDetectionStrategy, Component, signal } from "@angular/core";
import { TestBed } from "@angular/core/testing";
import { FormControl, FormGroup, ReactiveFormsModule } from "@angular/forms";
import { describe, expect, it, vi } from "vitest";

import { TextesTraduitsService, TexteTraduit } from "../../core/i18n/textes-traduits.service";
import { ChampComponent } from "./champ";
import { TexteMultilingueComponent } from "./texte-multilingue";

@Component({
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [ReactiveFormsModule, ChampComponent, TexteMultilingueComponent],
  template: `
    <form [formGroup]="form">
      <app-champ libelle="Conditions générales de vente">
        <app-texte-multilingue table="parametres_documents" [ligneId]="ligne()" champ="conditions_generales" [controle]="form.controls.cgv" multiligne>
          <textarea id="conditionsGenerales" class="input" formControlName="cgv"></textarea>
        </app-texte-multilingue>
      </app-champ>
    </form>
  `,
})
class HoteTestComponent {
  readonly ligne = signal<number | null>(1);
  readonly form = new FormGroup({ cgv: new FormControl("Nos conditions", { nonNullable: true }) });
}

async function monter(ligne: number | null, lus: TexteTraduit[] = []) {
  const lire = vi.fn().mockResolvedValue(lus);
  const enregistrer = vi.fn().mockResolvedValue(undefined);
  TestBed.configureTestingModule({
    imports: [HoteTestComponent],
    providers: [{ provide: TextesTraduitsService, useValue: { disponible: true, lire, enregistrer } }],
  });
  const fixture = TestBed.createComponent(HoteTestComponent);
  fixture.componentInstance.ligne.set(ligne);
  fixture.detectChanges();
  await fixture.whenStable();
  fixture.detectChanges();
  const el = fixture.nativeElement as HTMLElement;
  const onglet = (code: string) => el.querySelector<HTMLButtonElement>(`[data-langue-texte="${code}"]`)!;
  const cliquer = async (code: string) => {
    onglet(code).click();
    fixture.detectChanges();
    await fixture.whenStable();
  };
  return { fixture, el, lire, enregistrer, onglet, cliquer };
}

describe("TexteMultilingueComponent", () => {
  it("affiche les onglets FR / EN / ES, le champ français d'abord, puis la traduction lue", async () => {
    const { el, lire, onglet, cliquer } = await monter(1, [
      { champ: "conditions_generales", langue: "en-GB", texte: "Our terms" },
      { champ: "mentions_devis", langue: "en-GB", texte: "Autre champ" },
    ]);
    expect(lire).toHaveBeenCalledWith("parametres_documents", 1);
    expect([...el.querySelectorAll("[data-langue-texte]")].map((b) => b.textContent?.trim())).toEqual(["FR", "EN •", "ES"]);
    expect(onglet("fr").getAttribute("aria-pressed")).toBe("true");
    // Le champ français garde son id et son libellé.
    const francais = el.querySelector<HTMLTextAreaElement>("#conditionsGenerales")!;
    expect(francais.value).toBe("Nos conditions");
    expect(el.querySelector("label")?.getAttribute("for")).toBe("conditionsGenerales");
    expect(el.querySelector("[data-texte-traduit]")).toBeNull();

    await cliquer("en-GB");
    const anglais = el.querySelector<HTMLTextAreaElement>('[data-texte-traduit="en-GB"]')!;
    expect(anglais.value).toBe("Our terms");
    expect(francais.closest(".hidden")).not.toBeNull();
    expect(el.querySelector('[data-texte-multilingue="vide"]')).toBeNull();
  });

  it("un onglet vide dit que le texte français est utilisé ; la saisie s'enregistre à la perte du focus", async () => {
    const { fixture, el, enregistrer, cliquer } = await monter(1);
    await cliquer("es-ES");
    expect(el.querySelector('[data-texte-multilingue="vide"]')?.textContent?.trim()).toBe("Vide : le texte français est utilisé.");

    const espagnol = el.querySelector<HTMLTextAreaElement>('[data-texte-traduit="es-ES"]')!;
    espagnol.value = "Nuestras condiciones";
    espagnol.dispatchEvent(new Event("input"));
    espagnol.dispatchEvent(new Event("blur"));
    await fixture.whenStable();
    fixture.detectChanges();
    expect(enregistrer).toHaveBeenCalledWith("parametres_documents", 1, [
      { champ: "conditions_generales", langue: "en-GB", texte: "" },
      { champ: "conditions_generales", langue: "es-ES", texte: "Nuestras condiciones" },
    ]);
    expect(el.querySelector('[data-texte-multilingue="vide"]')).toBeNull();

    // Sans changement, rien n'est renvoyé.
    espagnol.dispatchEvent(new Event("blur"));
    await fixture.whenStable();
    expect(enregistrer).toHaveBeenCalledTimes(1);
  });

  it("ligne sans id : EN et ES désactivés, le champ français seul", async () => {
    const { el, lire, onglet } = await monter(null);
    expect(lire).not.toHaveBeenCalled();
    expect(onglet("fr").disabled).toBe(false);
    expect(onglet("en-GB").disabled).toBe(true);
    expect(onglet("es-ES").disabled).toBe(true);
    expect(el.querySelector('[data-texte-multilingue="sans-ligne"]')?.textContent?.trim()).toBe("Enregistrez d'abord le texte français.");
    expect(el.querySelector("#conditionsGenerales")?.closest(".hidden")).toBeNull();
  });
});
