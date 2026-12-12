import { ChangeDetectionStrategy, Component } from "@angular/core";
import { TestBed } from "@angular/core/testing";
import { FormControl, FormGroup, ReactiveFormsModule } from "@angular/forms";
import { vi } from "vitest";

import { AdressesFranceService, PropositionAdresse } from "../../core/adresses-france.service";
import { AutocompletionAdresseDirective } from "./autocompletion-adresse";

@Component({
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [ReactiveFormsModule, AutocompletionAdresseDirective],
  template: `
    <div [formGroup]="adresse">
      <input id="adresseLigne1" formControlName="ligne1" appAutocompletionAdresse [groupeAdresse]="adresse" />
      <input id="codePostal" formControlName="codePostal" appAutocompletionAdresse="codePostal" [groupeAdresse]="adresse" />
      <input id="ville" formControlName="ville" />
      <input id="pays" formControlName="pays" />
    </div>
  `,
})
class HoteAdresseTestComponent {
  readonly adresse = new FormGroup({
    ligne1: new FormControl("", { nonNullable: true }),
    codePostal: new FormControl("", { nonNullable: true }),
    ville: new FormControl("", { nonNullable: true }),
    pays: new FormControl("", { nonNullable: true }),
  });
}

const EXEMPLES: PropositionAdresse[] = [
  {
    libelle: "12 Rue des Artisans 69007 Lyon",
    ligne1: "12 Rue des Artisans",
    codePostal: "69007",
    ville: "Lyon",
    contexte: "69, Rhône, Auvergne-Rhône-Alpes",
    typeAdresse: "housenumber",
  },
  {
    libelle: "12 Rue des Arts 31000 Toulouse",
    ligne1: "12 Rue des Arts",
    codePostal: "31000",
    ville: "Toulouse",
    contexte: "31, Haute-Garonne, Occitanie",
    typeAdresse: "housenumber",
  },
];

describe("AutocompletionAdresseDirective", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });

  afterEach(() => {
    vi.useRealTimers();
    document.querySelectorAll(".cdk-overlay-container").forEach((el) => (el.innerHTML = ""));
  });

  it("propose des adresses après debounce et remplit ligne1, codePostal, ville et pays au clavier", async () => {
    const rechercher = vi.fn().mockResolvedValue(EXEMPLES);
    TestBed.configureTestingModule({
      imports: [HoteAdresseTestComponent],
      providers: [{ provide: AdressesFranceService, useValue: { rechercher } }],
    });

    const fixture = TestBed.createComponent(HoteAdresseTestComponent);
    fixture.detectChanges();

    const input = fixture.nativeElement.querySelector("#adresseLigne1") as HTMLInputElement;
    input.focus();
    input.value = "12 rue des art";
    input.dispatchEvent(new Event("input"));

    await vi.advanceTimersByTimeAsync(320);
    fixture.detectChanges();

    expect(rechercher).toHaveBeenCalledWith("12 rue des art", undefined);
    const options = document.querySelectorAll('[data-autocompletion="liste"] [role="option"]');
    expect(options.length).toBe(2);

    // Flèche bas → sélectionne la 2e proposition (Toulouse) puis Entrée
    input.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true }));
    input.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    fixture.detectChanges();

    const vals = fixture.componentInstance.adresse.getRawValue();
    expect(vals).toEqual({
      ligne1: "12 Rue des Arts",
      codePostal: "31000",
      ville: "Toulouse",
      pays: "France",
    });
    expect(document.querySelector('[data-autocompletion="liste"]')).toBeNull();
  });

  it("se désactive automatiquement lorsque le pays n'est pas la France", async () => {
    const rechercher = vi.fn().mockResolvedValue(EXEMPLES);
    TestBed.configureTestingModule({
      imports: [HoteAdresseTestComponent],
      providers: [{ provide: AdressesFranceService, useValue: { rechercher } }],
    });

    const fixture = TestBed.createComponent(HoteAdresseTestComponent);
    fixture.componentInstance.adresse.controls.pays.setValue("Belgique");
    fixture.detectChanges();

    const input = fixture.nativeElement.querySelector("#adresseLigne1") as HTMLInputElement;
    input.focus();
    input.value = "10 rue royale";
    input.dispatchEvent(new Event("input"));

    await vi.advanceTimersByTimeAsync(350);
    expect(rechercher).not.toHaveBeenCalled();
  });

  it("propose la commune à partir du code postal sans écraser la rue existante", async () => {
    const rechercher = vi.fn().mockResolvedValue([
      {
        libelle: "Lyon 7e Arrondissement",
        ligne1: "",
        codePostal: "69007",
        ville: "Lyon",
        contexte: "69, Rhône",
        typeAdresse: "municipality",
      },
    ]);
    TestBed.configureTestingModule({
      imports: [HoteAdresseTestComponent],
      providers: [{ provide: AdressesFranceService, useValue: { rechercher } }],
    });

    const fixture = TestBed.createComponent(HoteAdresseTestComponent);
    fixture.componentInstance.adresse.controls.ligne1.setValue("5 Rue Existante");
    fixture.detectChanges();

    const cp = fixture.nativeElement.querySelector("#codePostal") as HTMLInputElement;
    cp.focus();
    cp.value = "69007";
    cp.dispatchEvent(new Event("input"));

    await vi.advanceTimersByTimeAsync(320);
    fixture.detectChanges();

    expect(rechercher).toHaveBeenCalledWith("69007", { codePostal: "69007", typeFiltre: "municipality" });
    cp.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));

    expect(fixture.componentInstance.adresse.getRawValue()).toEqual({
      ligne1: "5 Rue Existante",
      codePostal: "69007",
      ville: "Lyon",
      pays: "France",
    });
  });
});
