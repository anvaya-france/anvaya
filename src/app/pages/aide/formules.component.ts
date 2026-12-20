import { ChangeDetectionStrategy, Component, DestroyRef, computed, inject, signal } from "@angular/core";
import { FormControl, ReactiveFormsModule } from "@angular/forms";

import { versErreurApp } from "../../core/commande";
import {
  EssaiExpression,
  LIBELLES_TYPE,
  VerificationExpression,
  decouperErreur,
  formaterValeur,
} from "../../core/expressions/expression.model";
import { ExpressionService } from "../../core/expressions/expression.service";
import { ChampExpressionComponent } from "../../shared/expressions/champ-expression";
import { PageHeaderComponent } from "../../shared/page-header.component";

interface Exemple {
  titre: string;
  formule: string;
  valeurs: Record<string, string>;
  explication: string;
}

const EXEMPLES: Exemple[] = [
  {
    titre: $localize`:Titre d'un exemple de formule:Prix au m² (grille de prix)`,
    formule: "prix_base * largeur * hauteur / 1000000",
    valeurs: { prix_base: "85", largeur: "1200", hauteur: "1350" },
    explication: $localize`:Explication d'un exemple de formule:85 € le m², pour une fenêtre de 1200 × 1350 mm (1,62 m²).`,
  },
  {
    titre: $localize`:Titre d'un exemple de formule:Joint périphérique, en mètres`,
    formule: "2 * (largeur + hauteur) / 1000",
    valeurs: { largeur: "1200", hauteur: "1350" },
    explication: $localize`:Explication d'un exemple de formule:Quantité d'un composant calculée à partir des dimensions.`,
  },
  {
    titre: $localize`:Titre d'un exemple de formule:Paumelles selon la hauteur`,
    formule: "if(hauteur > 2000, 4, 3)",
    valeurs: { hauteur: "2150" },
    explication: $localize`:Explication d'un exemple de formule:4 paumelles au-delà de 2 m, sinon 3.`,
  },
  {
    titre: $localize`:Titre d'un exemple de formule:10 achetés, 1 offert`,
    formule: "floor(quantite / 11)",
    valeurs: { quantite: "25" },
    explication: $localize`:Explication d'un exemple de formule:Quantité offerte : 2 pour 25 commandés.`,
  },
  {
    titre: $localize`:Titre d'un exemple de formule:Remise de 5 % au-delà de 20 m²`,
    formule: "if(quantite >= 20, 5, 0)",
    valeurs: { quantite: "24" },
    explication: $localize`:Explication d'un exemple de formule:Une remise s'écrit en pourcentage : 5 pour 5 %.`,
  },
  {
    titre: $localize`:Titre d'un exemple de formule:Ouverture oscillo-battante`,
    formule: "ouverture IN ('ob', 'of')", // i18n-ignorer (formule)
    valeurs: { ouverture: "ob" },
    explication: $localize`:Explication d'un exemple de formule:Condition : vraie si la réponse est l'une des deux.`,
  },
  {
    titre: $localize`:Titre d'un exemple de formule:Valeur par défaut`,
    formule: "coalesce(largeur, 900)",
    valeurs: { largeur: "" },
    explication: $localize`:Explication d'un exemple de formule:Largeur vide : 900 est pris à la place.`,
  },
  {
    titre: $localize`:Titre d'un exemple de formule:Carte mère compatible (Réponses proposées si)`,
    formule: "reponse.socket = processeur.socket",
    valeurs: { "reponse.socket": "am5", "processeur.socket": "am5" },
    explication: $localize`:Explication d'un exemple de formule:Lue pour chaque carte mère : seules celles du socket du processeur choisi sont proposées.`,
  },
  {
    titre: $localize`:Titre d'un exemple de formule:Alimentation assez puissante`,
    formule: "reponse.puissance >= processeur.consommation + carte_graphique.consommation + 150",
    valeurs: { "reponse.puissance": "750", "processeur.consommation": "125", "carte_graphique.consommation": "320" },
    explication: $localize`:Explication d'un exemple de formule:750 W couvrent 125 + 320 W avec 150 W de marge.`,
  },
  {
    titre: $localize`:Titre d'un exemple de formule:Taille du cadre selon le cycliste`,
    formule: "if(taille_cycliste < 165, 's', if(taille_cycliste < 178, 'm', 'l'))",
    valeurs: { taille_cycliste: "172" },
    explication: $localize`:Explication d'un exemple de formule:Réponse fixée par une règle : M pour 172 cm.`,
  },
  {
    titre: $localize`:Titre d'un exemple de formule:Majoration hors standard (règle « Ajuster le prix »)`,
    formule: "montant.base * 0.10",
    valeurs: { "montant.base": "750" },
    explication: $localize`:Explication d'un exemple de formule, la condition est une formule:Avec la condition ${"NOT est_standard(largeur) OR NOT est_standard(hauteur)"}:condition: : 75 € de plus sur une base de 750 €.`,
  },
  {
    titre: $localize`:Titre d'un exemple de formule:Prix minimum (règle « Ajuster le prix », en dernier)`,
    formule: "greatest(0, 500 - montant.total)",
    valeurs: { "montant.total": "420" },
    explication: $localize`:Explication d'un exemple de formule:Un produit à 420 € est porté à 500 € ; au-delà de 500 €, rien n'est ajouté.`,
  },
];

const FONCTIONS: { signature: string; role: string; exemple: string }[] = [
  { signature: $localize`:Signature d'une fonction des formules ; le nom de la fonction ne se traduit pas, ses arguments si:${"if"}:fonction:(condition, si vrai, si faux)`, role: $localize`:Rôle d'une fonction des formules:Choix entre deux valeurs`, exemple: "if(hauteur > 2000, 4, 3)" },
  { signature: $localize`:Signature d'une fonction des formules ; le nom de la fonction ne se traduit pas, ses arguments si:${"round"}:fonction:(nombre, décimales)`, role: $localize`:Rôle d'une fonction des formules:Arrondi (la moitié s'éloigne de zéro)`, exemple: "round(largeur / 3, 1)" },
  { signature: $localize`:Signature d'une fonction des formules ; le nom de la fonction ne se traduit pas, ses arguments si:${"floor"}:fonction:(nombre) · ${"ceil"}:fonction2:(nombre)`, role: $localize`:Rôle d'une fonction des formules:Arrondi à l'entier inférieur · supérieur`, exemple: "ceil(largeur / 600)" },
  { signature: "least(a, b…) · greatest(a, b…)", role: $localize`:Rôle d'une fonction des formules:Le plus petit · le plus grand`, exemple: "least(largeur, 1600)" },
  { signature: $localize`:Signature d'une fonction des formules ; le nom de la fonction ne se traduit pas, ses arguments si:${"coalesce"}:fonction:(valeur, si vide…)`, role: $localize`:Rôle d'une fonction des formules:Première valeur renseignée`, exemple: "coalesce(largeur, 900)" },
  { signature: $localize`:Signature d'une fonction des formules ; le nom de la fonction ne se traduit pas, ses arguments si:${"is_null"}:fonction:(valeur)`, role: $localize`:Rôle d'une fonction des formules:Vrai si la valeur est vide`, exemple: "is_null(poignee)" },
  { signature: $localize`:Signature d'une fonction des formules ; le nom de la fonction ne se traduit pas, ses arguments si:${"label"}:fonction:(question)`, role: $localize`:Rôle d'une fonction des formules:Libellé de la réponse choisie`, exemple: "label(poignee)" },
  { signature: $localize`:Signature d'une fonction des formules ; le nom de la fonction ne se traduit pas, ses arguments si:${"count"}:fonction:(sous-produits, condition)`, role: $localize`:Rôle d'une fonction des formules:Nombre de sous-produits (qui vérifient la condition)`, exemple: "count(vantaux, ouverture = 'ob')" },
  { signature: $localize`:Signature d'une fonction des formules ; le nom de la fonction ne se traduit pas, ses arguments si:${"sum · min · max"}:fonctions:(sous-produits, nombre)`, role: $localize`:Rôle d'une fonction des formules:Somme, minimum, maximum sur les sous-produits`, exemple: "sum(vantaux, largeur)" },
  { signature: $localize`:Signature d'une fonction des formules ; le nom de la fonction ne se traduit pas, ses arguments si:${"est_standard"}:fonction:(question nombre)`, role: $localize`:Rôle d'une fonction des formules:Vrai si la valeur est une valeur standard (ou si la question n'en a pas)`, exemple: "NOT est_standard(largeur)" }, // i18n-ignorer (formule)
  {
    signature: $localize`:Signature d'une fonction des formules ; le nom de la fonction ne se traduit pas, ses arguments si:${"standard_dessous"}:fonction: · ${"standard_dessus"}:fonction2:(question nombre)`,
    role: $localize`:Rôle d'une fonction des formules:Valeur standard la plus proche, en dessous · au-dessus`,
    exemple: "standard_dessus(largeur) - largeur",
  },
];

const REFERENCES: { ecriture: string; sens: string }[] = [
  { ecriture: "largeur", sens: $localize`:Ce qu'une référence des formules désigne:Réponse à une question, ou variable, du produit configuré` },
  { ecriture: "article.code · article.designation", sens: $localize`:Ce qu'une référence des formules désigne:Code et désignation de l'article` },
  { ecriture: "article.famille · article.nature", sens: $localize`:Ce qu'une référence des formules désigne:Code de la famille de l'article et sa nature (fourniture, produit…)` },
  { ecriture: "article.familles", sens: $localize`:Ce qu'une référence des formules désigne, avec un exemple de formule:Liste : sa famille et toutes les familles parentes - ${"'QUINCAILLERIE' IN article.familles"}:exemple:` },
  { ecriture: "article.essence", sens: $localize`:Ce qu'une référence des formules désigne:Propriété de l'article (Bibliothèque › Référentiel › Propriétés des articles)` },
  { ecriture: "poignee.couleur", sens: $localize`:Ce qu'une référence des formules désigne:Propriété de l'article choisi par une réponse` },
  { ecriture: "reponse.socket", sens: $localize`:Ce qu'une référence des formules désigne:Propriété de l'article de la réponse examinée (« Réponses proposées si », « disponible si »)` },
  { ecriture: "parent.largeur", sens: $localize`:Ce qu'une référence des formules désigne:Réponse du produit parent (depuis un sous-produit)` },
  { ecriture: "vantaux[1].ouverture", sens: $localize`:Ce qu'une référence des formules désigne:Réponse du premier sous-produit` },
  { ecriture: "client.code · client.tarif", sens: $localize`:Ce qu'une référence des formules désigne:Code du client et nom de sa liste de prix` },
  { ecriture: "quantite", sens: $localize`:Ce qu'une référence des formules désigne, 2.5 est un nombre écrit comme dans une formule:Quantité commandée, en unités (2.5)` },
  { ecriture: "prix_base", sens: $localize`:Ce qu'une référence des formules désigne:Prix de la ligne de grille, en euros (formules de grille seulement)` },
  {
    ecriture: "montant.base · montant.total · montant.vitrage",
    sens: $localize`:Ce qu'une référence des formules désigne:Prix de base, total avant la règle, plus-value des réponses d'une question, en euros (règles « Ajuster le prix » du configurateur)`,
  },
  {
    ecriture: "ligne.prix_unitaire · ligne.remise · ligne.total_ht",
    sens: $localize`:Ce qu'une référence des formules désigne:Prix unitaire HT avant remise (€), remise (%), total HT (€) d'une ligne de devis (règles de validation des devis seulement)`,
  },
  {
    ecriture: "ligne.taux_marque · ligne.taux_marge",
    sens: $localize`:Ce qu'une référence des formules désigne:Taux de marque (marge ÷ prix de vente net) et taux de marge (marge ÷ coût), en % ; vides sans coût (règles de validation des devis)`,
  },
  {
    ecriture: "document.total_ht · document.remise · document.taux_marque · document.taux_marge",
    sens: $localize`:Ce qu'une référence des formules désigne:Total HT (€), remise globale (%), taux de marque et de marge du devis (règles de validation des devis)`,
  },
];

/** Délai après la dernière frappe avant d'essayer la formule. */
const DELAI_ESSAI = 300;

/** Aide › Formules de calcul : le langage des formules du catalogue et un essai en direct. */
@Component({
  selector: "app-formules",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [ChampExpressionComponent, PageHeaderComponent, ReactiveFormsModule],
  template: `
    <app-page-header title="Formules de calcul" i18n-title subtitle="Le langage des grilles de prix, des quantités et des conditions du catalogue." i18n-subtitle />

    <div class="grid max-w-5xl gap-6">
      <section class="card p-6" data-formule="essai">
        <h2 class="text-base font-semibold text-zinc-900" i18n>Essayer une formule</h2>
        <p class="mt-1 text-sm text-zinc-500" i18n>Tapez une formule : un champ de valeur d'essai apparaît pour chaque code utilisé.</p>
        <div class="mt-4">
          <app-champ-expression
            [formControl]="formule"
            usage="valeur"
            [ouvert]="true"
            [lignes]="3"
            cle="essai"
            [placeholder]="textes.exemple"
            (verifiee)="surVerification($event)"
          />
        </div>

        @if (references().length) {
          <h3 class="mt-5 text-sm font-semibold text-zinc-800" i18n>Valeurs d'essai</h3>
          <p class="text-xs text-zinc-500" i18n="Valeurs d'essai d'une formule ; « cle; laiton » est un exemple de liste saisie ; oui et non se saisissent aussi yes, no, sí, true, false">Laissez vide pour une valeur manquante ; oui / non ; une liste : cle; laiton.</p>
          <div class="mt-2 grid gap-3 sm:grid-cols-3">
            @for (r of references(); track r) {
              <label class="block">
                <span class="font-mono text-xs text-zinc-600">{{ r }}</span>
                <input class="input mt-1" autocomplete="off" [attr.data-valeur]="r" [value]="valeurs()[r] ?? ''" (input)="changerValeur(r, $any($event.target).value)" />
              </label>
            }
          </div>
        }
        @if (nonEssayables().length) {
          <p class="mt-3 text-xs text-zinc-500" i18n>Les sous-produits ({{ nonEssayables().join(", ") // i18n(ph="sousProduits") }}) ne s'essaient que dans le configurateur.</p>
        }

        @if (essaiAffiche(); as e) {
          <div class="mt-5 rounded-lg border px-4 py-3" [class]="e.valide ? 'border-emerald-200 bg-emerald-50' : 'border-rose-200 bg-rose-50'" data-formule="resultat">
            @if (e.valide && e.resultat) {
              <p class="text-sm text-zinc-700" i18n="Résultat de l'essai d'une formule, suivi de son type">
                Résultat : <strong class="text-lg text-zinc-900" data-formule="valeur">{{ resultatAffiche() // i18n(ph="resultat") }}</strong>
                <span class="ml-1 text-zinc-500">({{ typeAffiche() // i18n(ph="type") }})</span>
              </p>
            } @else if (erreurEssai(); as err) {
              <p class="text-sm text-rose-800" data-formule="erreur">{{ err.message }}</p>
              <p class="mt-1 whitespace-pre-wrap break-all font-mono text-xs text-zinc-700">{{ err.avant }}<span class="rounded-sm bg-rose-100 text-rose-800 underline decoration-rose-600 decoration-wavy">{{ err.faute }}</span>{{ err.apres }}</p>
            }
          </div>
        }

        <h3 class="mt-6 text-sm font-semibold text-zinc-800" i18n="Exemples de formules">Exemples</h3>
        <ul class="mt-2 divide-y divide-zinc-100">
          @for (x of exemples; track x.titre; let i = $index) {
            <li class="flex items-center justify-between gap-4 py-2">
              <div class="min-w-0">
                <p class="text-sm font-medium text-zinc-800">{{ x.titre }}</p>
                <p class="font-mono text-xs text-zinc-600">{{ x.formule }}</p>
                <p class="text-xs text-zinc-500">{{ x.explication }}</p>
              </div>
              <button type="button" class="btn btn-secondary shrink-0" [attr.data-exemple]="i" (click)="charger(x)" i18n="Bouton qui essaie un exemple de formule">Essayer</button>
            </li>
          }
        </ul>
      </section>

      <section class="card p-6">
        <h2 class="text-base font-semibold text-zinc-900" i18n>Écrire une formule</h2>
        <ul class="mt-3 list-disc space-y-1 pl-5 text-sm text-zinc-700">
          <li i18n="Aide des formules ; les exemples de formules (codes, opérateurs, fonctions) ne se traduisent pas"><strong>Unités courantes :</strong> quantité 2.5 ; prix en euros HT (12.50) ; pourcentage 10 pour 10 % ; dimensions telles que saisies (mm, cm…).</li>
          <li i18n="Aide des formules ; les exemples de formules (codes, opérateurs, fonctions) ne se traduisent pas"><strong>Décimales avec un point :</strong> 1.5. La virgule sépare les arguments d'une fonction : round(x, 2).</li>
          <li i18n="Aide des formules ; les exemples de formules (codes, opérateurs, fonctions) ne se traduisent pas"><strong>Textes entre apostrophes :</strong> 'ob'. Une apostrophe dans un texte se double : 'l''atelier'. Les majuscules ne comptent pas.</li>
          <li i18n="Aide des formules ; les exemples de formules (codes, opérateurs, fonctions) ne se traduisent pas"><strong>Codes en minuscules,</strong> sans accents : lettres, chiffres et _ (largeur, nb_vantaux).</li>
          <li i18n="Aide des formules ; les exemples de formules (codes, opérateurs, fonctions) ne se traduisent pas"><strong>Calculs :</strong> + − * / (division exacte), parenthèses. <strong>Comparaisons :</strong> = &lt;&gt; &lt; &lt;= &gt; &gt;=, et IN pour une liste : ouverture IN ('ob', 'fixe').</li>
          <li i18n="Aide des formules ; les exemples de formules (codes, opérateurs, fonctions) ne se traduisent pas"><strong>Conditions :</strong> AND, OR, NOT ; AND passe avant OR. Une seule comparaison à la fois : largeur &gt;= 400 AND largeur &lt;= 1600.</li>
        </ul>

        <h3 class="mt-5 text-sm font-semibold text-zinc-800" i18n>Ce qu'une formule peut lire</h3>
        <table class="mt-2 w-full text-sm">
          <tbody class="divide-y divide-zinc-100">
            @for (r of references_; track r.ecriture) {
              <tr><td class="py-1.5 pr-4 font-mono text-xs text-zinc-800">{{ r.ecriture }}</td><td class="py-1.5 text-zinc-600">{{ r.sens }}</td></tr>
            }
          </tbody>
        </table>

        <h3 class="mt-5 text-sm font-semibold text-zinc-800" i18n="Fonctions des formules">Fonctions</h3>
        <table class="mt-2 w-full text-sm">
          <tbody class="divide-y divide-zinc-100">
            @for (f of fonctions; track f.signature) {
              <tr>
                <td class="py-1.5 pr-4 font-mono text-xs text-zinc-800">{{ f.signature }}</td>
                <td class="py-1.5 pr-4 text-zinc-600">{{ f.role }}</td>
                <td class="py-1.5 font-mono text-xs text-zinc-500">{{ f.exemple }}</td>
              </tr>
            }
          </tbody>
        </table>

        <h3 class="mt-5 text-sm font-semibold text-zinc-800" i18n>Valeurs vides</h3>
        <ul class="mt-2 list-disc space-y-1 pl-5 text-sm text-zinc-700">
          <li i18n="Aide des formules ; les exemples de formules (codes, opérateurs, fonctions) ne se traduisent pas">Une question sans réponse, masquée ou absente du produit est <strong>vide</strong>.</li>
          <li i18n="Aide des formules ; les exemples de formules (codes, opérateurs, fonctions) ne se traduisent pas">Un calcul avec une valeur vide donne vide ; une comparaison &lt; &lt;= &gt; &gt;= avec une valeur vide est fausse.</li>
          <li i18n="Aide des formules ; les exemples de formules (codes, opérateurs, fonctions) ne se traduisent pas">= et &lt;&gt; acceptent le vide : ouverture &lt;&gt; 'ob' est vrai quand ouverture est vide.</li>
          <li i18n="Aide des formules ; les exemples de formules (codes, opérateurs, fonctions) ne se traduisent pas">Une condition vide est fausse ; un prix ou une quantité vide est une erreur. coalesce et is_null traitent le vide.</li>
        </ul>
      </section>
    </div>
  `,
})
export class FormulesComponent {
  private readonly service = inject(ExpressionService);

  protected readonly exemples = EXEMPLES;
  protected readonly fonctions = FONCTIONS;
  protected readonly references_ = REFERENCES;
  protected readonly textes = {
    exemple: $localize`:Exemple dans le champ d'essai d'une formule:ex. ${"prix_base * largeur * hauteur / 1000000"}:formule:`,
  };

  protected readonly formule = new FormControl<string | null>(null);
  protected readonly references = signal<string[]>([]);
  protected readonly nonEssayables = signal<string[]>([]);
  protected readonly valeurs = signal<Record<string, string>>({});
  protected readonly essai = signal<EssaiExpression | null>(null);
  /** La formule passe le contrôle du champ (sinon l'erreur est déjà affichée sous le champ). */
  private readonly formuleValide = signal(true);
  /** Résultat, ou erreur survenue au calcul seulement (ex. division par zéro). */
  protected readonly essaiAffiche = computed(() => {
    const e = this.essai();
    return e && (e.valide || this.formuleValide()) ? e : null;
  });

  protected readonly resultatAffiche = computed(() => {
    const r = this.essai()?.resultat;
    return r ? formaterValeur(r) : "";
  });
  protected readonly typeAffiche = computed(() => {
    const e = this.essai();
    if (!e?.resultat) return "";
    return e.resultat.type === "vide" ? $localize`:Type du résultat d'une formule sans valeur:valeur manquante` : LIBELLES_TYPE[e.typeResultat ?? "inconnu"];
  });
  protected readonly erreurEssai = computed(() => {
    const e = this.essai()?.erreur;
    return e ? { message: e.message, ...decouperErreur(this.formule.value ?? "", e.debut, e.fin) } : null;
  });

  private minuteur: ReturnType<typeof setTimeout> | null = null;
  private numero = 0;

  constructor() {
    this.formule.valueChanges.subscribe(() => this.planifier());
    inject(DestroyRef).onDestroy(() => this.minuteur && clearTimeout(this.minuteur));
  }

  /** Les références d'une formule bien écrite donnent les champs de valeurs d'essai. */
  protected surVerification(v: VerificationExpression): void {
    this.formuleValide.set(v.valide);
    if (!v.references.length && !v.valide) return; // erreur de syntaxe : on garde les champs
    this.references.set(v.references.filter((r) => !r.includes("[]")));
    this.nonEssayables.set([...new Set(v.references.filter((r) => r.includes("[]")).map((r) => r.split("[")[0]))]);
    this.planifier();
  }

  protected changerValeur(reference: string, valeur: string): void {
    this.valeurs.update((v) => ({ ...v, [reference]: valeur }));
    this.planifier();
  }

  protected charger(x: Exemple): void {
    this.formuleValide.set(true);
    this.valeurs.set({ ...x.valeurs });
    this.references.set(Object.keys(x.valeurs));
    this.nonEssayables.set([]);
    this.formule.setValue(x.formule);
  }

  private planifier(): void {
    if (this.minuteur) clearTimeout(this.minuteur);
    if (!this.service.disponible) return;
    this.minuteur = setTimeout(() => void this.essayer(), DELAI_ESSAI);
  }

  private async essayer(): Promise<void> {
    const texte = this.formule.value ?? "";
    const numero = ++this.numero;
    if (!texte.trim()) {
      this.essai.set(null);
      return;
    }
    const valeurs = Object.fromEntries(this.references().map((r) => [r, this.valeurs()[r] ?? ""]));
    try {
      const e = await this.service.essayer(texte, "valeur", valeurs);
      if (numero === this.numero) this.essai.set(e);
    } catch (e) {
      if (numero === this.numero) {
        this.essai.set({ valide: false, typeResultat: null, resultat: null, references: [], erreur: { debut: 0, fin: 0, message: versErreurApp(e).message } });
      }
    }
  }
}
