import { TestBed } from "@angular/core/testing";
import { afterEach, describe, expect, it, vi } from "vitest";

import { Langue, definirLangueCourante } from "../../../core/i18n/langue";
import { NotificationService } from "../../../shared/ui/notifications";
import { LangueParamComponent } from "./langue.component";

type Changer = (langue: Langue) => Promise<void>;

function monter(changer: Changer) {
  TestBed.configureTestingModule({ imports: [LangueParamComponent] });
  const fixture = TestBed.createComponent(LangueParamComponent);
  (fixture.componentInstance as unknown as { changer: Changer }).changer = changer;
  fixture.detectChanges();
  const el = fixture.nativeElement as HTMLElement;
  const radio = (code: string) => el.querySelector<HTMLInputElement>(`[data-langue="${code}"] input[type=radio]`)!;
  return { fixture, el, radio };
}

describe("Préférences › Langue", () => {
  afterEach(() => definirLangueCourante("fr"));

  it("propose les trois langues, chacune écrite dans sa langue, la courante cochée", () => {
    definirLangueCourante("es-ES");
    const { el, radio } = monter(vi.fn());
    const noms = [...el.querySelectorAll("[data-langue] span")].map((s) => [s.textContent?.trim(), s.getAttribute("lang")]);
    // Les tests tournent en mode développement : la pseudo-langue s'y ajoute, sans attribut `lang`.
    expect(noms).toEqual([
      ["Français", "fr"],
      ["English", "en-GB"],
      ["Español", "es-ES"],
      ["⟦Pseudo-langue⟧", null],
    ]);
    expect(radio("es-ES").checked).toBe(true);
    expect(radio("fr").checked).toBe(false);
  });

  it("dit que la langue des documents se règle sur chaque fiche", () => {
    const { el } = monter(vi.fn());
    expect(el.querySelector('[data-param-langue="aide-documents"]')?.textContent).toContain("fiche client ou fournisseur");
  });

  it("enregistre la langue choisie ; la langue courante ne change rien", async () => {
    const changer = vi.fn<Changer>().mockResolvedValue(undefined);
    const { fixture, radio } = monter(changer);
    radio("fr").dispatchEvent(new Event("change"));
    expect(changer).not.toHaveBeenCalled();

    radio("en-GB").dispatchEvent(new Event("change"));
    await fixture.whenStable();
    fixture.detectChanges();
    expect(changer).toHaveBeenCalledWith("en-GB");
    // La fenêtre va se recharger : les choix restent bloqués.
    expect(radio("es-ES").disabled).toBe(true);
  });

  it("une erreur est affichée et les choix sont rendus", async () => {
    const changer = vi.fn<Changer>().mockRejectedValue({ type: "base", message: "Registre illisible." });
    const { fixture, radio } = monter(changer);
    const erreur = vi.spyOn(TestBed.inject(NotificationService), "erreur");
    radio("es-ES").dispatchEvent(new Event("change"));
    await fixture.whenStable();
    fixture.detectChanges();
    expect(erreur).toHaveBeenCalledWith("Registre illisible.");
    expect(radio("es-ES").disabled).toBe(false);
  });
});
