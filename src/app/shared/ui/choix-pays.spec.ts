import { ChangeDetectionStrategy, Component } from "@angular/core";
import { TestBed } from "@angular/core/testing";
import { FormControl, ReactiveFormsModule } from "@angular/forms";

import { ChoixPaysComponent } from "./choix-pays";

@Component({
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [ReactiveFormsModule, ChoixPaysComponent],
  template: `<app-choix-pays [formControl]="pays" idChamp="pays" />`,
})
class HotePaysTestComponent {
  readonly pays = new FormControl("FR", { nonNullable: true });
}

function monter() {
  const fixture = TestBed.createComponent(HotePaysTestComponent);
  fixture.detectChanges();
  const input = fixture.nativeElement.querySelector("#pays") as HTMLInputElement;
  const taper = (texte: string) => {
    input.value = texte;
    input.dispatchEvent(new Event("input"));
    fixture.detectChanges();
  };
  const touche = (key: string) => {
    input.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true }));
    fixture.detectChanges();
  };
  const options = () => [...fixture.nativeElement.querySelectorAll('[role="option"]')] as HTMLElement[];
  return { fixture, input, taper, touche, options, controle: fixture.componentInstance.pays };
}

describe("ChoixPaysComponent", () => {
  it("affiche le nom du pays choisi et garde son code", () => {
    const { input, controle } = monter();
    expect(input.value).toBe("France");
    expect(controle.value).toBe("FR");
  });

  it("filtre la liste en tapant, puis choisit au clavier", () => {
    const { input, taper, touche, options, controle } = monter();
    taper("roum");
    expect(input.getAttribute("aria-expanded")).toBe("true");
    expect(options()[0].dataset["pays"]).toBe("RO");
    touche("Enter");
    expect(controle.value).toBe("RO");
    expect(input.value).toBe("Roumanie");
    expect(options().length).toBe(0);
  });

  it("descend dans la liste avec les flèches et choisit d'un clic", () => {
    const { taper, touche, options, controle } = monter();
    taper("al");
    touche("ArrowDown");
    const deuxieme = options()[1];
    expect(deuxieme.getAttribute("aria-selected")).toBeDefined();
    deuxieme.dispatchEvent(new MouseEvent("mousedown", { bubbles: true }));
    expect(controle.value).toBe(deuxieme.dataset["pays"]);
  });

  it("Échap rend le pays choisi ; un nom tapé en entier est retenu en quittant le champ", () => {
    const { input, taper, touche, controle } = monter();
    taper("belg");
    touche("Escape");
    expect(input.value).toBe("France");
    expect(controle.value).toBe("FR");
    taper("Allemagne");
    input.dispatchEvent(new Event("blur"));
    expect(controle.value).toBe("DE");
  });

  it("signale un pays non reconnu, enregistré avant les codes", () => {
    const { fixture, input, controle } = monter();
    controle.setValue("Atlantide");
    fixture.detectChanges();
    expect(input.value).toBe("Atlantide");
    expect(controle.errors?.["pays"]).toContain("Choisissez-le dans la liste");
  });
});
