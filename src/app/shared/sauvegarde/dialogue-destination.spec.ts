import { ChangeDetectionStrategy, Component, signal } from "@angular/core";
import { TestBed } from "@angular/core/testing";
import { describe, expect, it, vi } from "vitest";

import { SauvegardeService } from "../../core/sauvegarde.service";
import { DialogueDestinationComponent } from "./dialogue-destination";

@Component({
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [DialogueDestinationComponent],
  template: `<app-dialogue-destination [phrasePresente]="phrase()" />`,
})
class HoteTestComponent {
  readonly phrase = signal(false);
}

async function monter(phrase: boolean) {
  const testerDestination = vi.fn().mockResolvedValue({ empreinte: "SHA256:abc", connue: false });
  const enregistrerDestination = vi.fn().mockResolvedValue({ nom: "Cabinet" });
  TestBed.configureTestingModule({
    imports: [HoteTestComponent],
    providers: [{ provide: SauvegardeService, useValue: { testerDestination, enregistrerDestination } }],
  });
  const fixture = TestBed.createComponent(HoteTestComponent);
  fixture.componentInstance.phrase.set(phrase);
  fixture.detectChanges();
  await fixture.whenStable();
  fixture.detectChanges();
  return { el: fixture.nativeElement as HTMLElement, fixture, testerDestination, enregistrerDestination };
}

describe("DialogueDestinationComponent", () => {
  it("sans phrase secrète, pas de sauvegardes : la case est grisée et l'archive cochée", async () => {
    const { el } = await monter(false);
    const sauvegardes = el.querySelector<HTMLInputElement>('[data-destination="sauvegardes"]')!;
    expect(sauvegardes.disabled).toBe(true);
    expect(sauvegardes.checked).toBe(false);
    expect(el.querySelector<HTMLInputElement>('[data-destination="archives"]')!.checked).toBe(true);
    expect(el.textContent).toContain("phrase secrète des sauvegardes hors site");
  });

  it("avec la phrase, sauvegardes cochées ; une empreinte nouvelle doit être confirmée", async () => {
    const { el, fixture, testerDestination, enregistrerDestination } = await monter(true);
    expect(el.querySelector<HTMLInputElement>('[data-destination="sauvegardes"]')!.checked).toBe(true);
    el.querySelector<HTMLButtonElement>('[data-action="tester-destination"]')!.click();
    await fixture.whenStable();
    fixture.detectChanges();
    expect(testerDestination).toHaveBeenCalled();
    expect(el.querySelector('[data-destination="empreinte"]')?.textContent).toContain("SHA256:abc");
    el.querySelector<HTMLButtonElement>('[data-action="enregistrer-destination"]')!.click();
    await fixture.whenStable();
    fixture.detectChanges();
    expect(enregistrerDestination).not.toHaveBeenCalled();
    expect(el.querySelector('[data-destination="erreur"]')?.textContent).toContain("J'ai vérifié cette empreinte");
  });
});
