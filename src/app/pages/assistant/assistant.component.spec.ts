import { TestBed } from "@angular/core/testing";
import { provideRouter } from "@angular/router";
import { afterEach, describe, expect, it, vi } from "vitest";

import { Langue, definirLangueCourante } from "../../core/i18n/langue";
import { AssistantComponent } from "./assistant.component";

type Changer = (langue: Langue) => Promise<void>;

function monter(changer: Changer) {
  TestBed.configureTestingModule({ imports: [AssistantComponent], providers: [provideRouter([])] });
  const fixture = TestBed.createComponent(AssistantComponent);
  const composant = fixture.componentInstance as unknown as { changer: Changer; etape: { set(n: number): void } };
  composant.changer = changer;
  fixture.detectChanges();
  const el = fixture.nativeElement as HTMLElement;
  const bouton = (code: string) => el.querySelector<HTMLButtonElement>(`[data-assistant="langue"] [data-langue="${code}"]`);
  return { fixture, el, composant, bouton };
}

describe("Assistant de démarrage › langue", () => {
  afterEach(() => definirLangueCourante("fr"));

  it("propose d'abord les trois langues, la langue détectée choisie", () => {
    definirLangueCourante("en-GB");
    const { el, bouton } = monter(vi.fn());
    const boutons = [...el.querySelectorAll<HTMLButtonElement>('[data-assistant="langue"] [data-langue]')];
    expect(boutons.map((b) => [b.textContent?.trim(), b.getAttribute("lang")])).toEqual([
      ["Français", "fr"],
      ["English", "en-GB"],
      ["Español", "es-ES"],
    ]);
    expect(bouton("en-GB")?.getAttribute("aria-checked")).toBe("true");
    expect(bouton("fr")?.getAttribute("aria-checked")).toBe("false");
  });

  it("change la langue au clic ; la langue courante ne change rien", async () => {
    const changer = vi.fn<Changer>().mockResolvedValue(undefined);
    const { fixture, bouton } = monter(changer);
    bouton("fr")!.click();
    expect(changer).not.toHaveBeenCalled();
    bouton("es-ES")!.click();
    await fixture.whenStable();
    fixture.detectChanges();
    expect(changer).toHaveBeenCalledWith("es-ES");
    expect(bouton("en-GB")!.disabled).toBe(true);
  });

  it("le choix de la langue ne s'affiche qu'à la première étape", () => {
    const { fixture, el, composant } = monter(vi.fn());
    expect(el.querySelector('[data-assistant="langue"]')).not.toBeNull();
    composant.etape.set(2);
    fixture.detectChanges();
    expect(el.querySelector('[data-assistant="langue"]')).toBeNull();
  });
});
