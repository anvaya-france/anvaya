import { Pipe, PipeTransform, inject } from "@angular/core";
import { DomSanitizer, SafeHtml } from "@angular/platform-browser";

import { routeConnue } from "../../core/clippy/carte";

function echapperHtml(texte: string): string {
  return texte
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");
}

/** Code en ligne ; une route d'anvaya (`/factures/nouveau`) devient un lien vers l'écran. */
function codeOuLien(_: string, contenu: string): string {
  // Balises HTML (classes CSS), pas du texte affiché.
  if (/^\/[a-z0-9/-]+$/.test(contenu) && routeConnue(contenu)) {
    return `<button type="button" data-clippy-route="${contenu}" class="rounded bg-blue-50 px-1 py-0.5 font-mono text-[12px] text-blue-700 underline decoration-blue-300 underline-offset-2 hover:bg-blue-100">${contenu}</button>`; // i18n-ignorer
  }
  return `<code class="rounded bg-zinc-100 px-1 py-0.5 font-mono text-[12px] text-blue-800">${contenu}</code>`; // i18n-ignorer
}

function formaterInline(ligneEchappee: string): string {
  return ligneEchappee
    .replace(/`([^`\n]+)`/g, codeOuLien)
    .replace(/\*\*([^*\n]+)\*\*/g, '<strong class="font-semibold text-zinc-900">$1</strong>')
    .replace(/(^|[^*])\*([^*\n]+)\*(?!\*)/g, "$1<em>$2</em>");
}

/**
 * Transforme du Markdown léger (gras, italique, code inline, listes à puces) en HTML sûr.
 * Tout HTML brut est systématiquement échappé avant toute substitution (protection XSS stricte).
 */
export function formaterMarkdownSur(texte: string): string {
  if (!texte) return "";
  const lignes = echapperHtml(texte).replace(/\r\n/g, "\n").split("\n");
  const blocs: string[] = [];
  let itemsListe: string[] = [];

  const viderListe = () => {
    if (!itemsListe.length) return;
    blocs.push(`<ul class="my-1.5 list-disc space-y-1 pl-4">${itemsListe.join("")}</ul>`); // i18n-ignorer
    itemsListe = [];
  };

  for (const ligne of lignes) {
    const matchPuce = /^\s*(?:-|\*|•)\s+(.+)$/.exec(ligne);
    if (matchPuce) {
      itemsListe.push(`<li>${formaterInline(matchPuce[1])}</li>`);
      continue;
    }
    viderListe();
    if (!ligne.trim()) {
      blocs.push('<div class="h-1.5"></div>'); // i18n-ignorer
    } else {
      blocs.push(`<p class="leading-relaxed">${formaterInline(ligne)}</p>`);
    }
  }
  viderListe();
  return blocs.join("");
}

@Pipe({ name: "clippyMarkdown", standalone: true })
export class ClippyMarkdownPipe implements PipeTransform {
  private readonly sanitizer = inject(DomSanitizer);

  transform(valeur: string | null | undefined): SafeHtml {
    return this.sanitizer.bypassSecurityTrustHtml(formaterMarkdownSur(valeur ?? ""));
  }
}
