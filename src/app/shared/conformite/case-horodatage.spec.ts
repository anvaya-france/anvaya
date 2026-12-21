import { ChangeDetectionStrategy, Component, signal } from "@angular/core";
import { TestBed } from "@angular/core/testing";
import { describe, expect, it } from "vitest";

import { CaseHorodatageComponent } from "./case-horodatage";

@Component({
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [CaseHorodatageComponent],
  template: `<app-case-horodatage [actif]="actif()" (actifChange)="actif.set($event)" />`,
})
class HoteTestComponent {
  readonly actif = signal(true);
}

describe("CaseHorodatageComponent", () => {
  it("cochée par défaut, dit ce qui part, et remonte le choix", () => {
    const fixture = TestBed.createComponent(HoteTestComponent);
    fixture.detectChanges();
    const el = fixture.nativeElement as HTMLElement;
    const caseACocher = el.querySelector<HTMLInputElement>('[data-societes="horodatage"]')!;
    expect(caseACocher.checked).toBe(true);
    const texte = el.textContent ?? "";
    expect(texte).toContain("aucune donnée de vente ni de client");
    expect(texte).toContain("FreeTSA");
    expect(texte).toContain("Aide › Conformité");

    caseACocher.checked = false;
    caseACocher.dispatchEvent(new Event("change"));
    fixture.detectChanges();
    expect(fixture.componentInstance.actif()).toBe(false);
  });
});
