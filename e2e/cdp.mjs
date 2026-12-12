// Pilote de la fenêtre anvaya (WebView2) via le protocole Chrome DevTools.
// Utilise le WebSocket natif de Node (22+).
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

/** Fonctions injectées dans chaque page (y compris après un rechargement). */
const AIDES_PAGE = `
  window.__e2e = {
    trouver(sel) {
      const el = document.querySelector(sel);
      if (!el) throw new Error('Élément introuvable : ' + sel);
      return el;
    },
    trouverTexte(sel, texte) {
      const el = [...document.querySelectorAll(sel)].find((e) => e.textContent.includes(texte));
      if (!el) throw new Error('Élément introuvable : ' + sel + ' contenant « ' + texte + ' »');
      return el;
    },
    saisir(sel, valeur) {
      const el = this.trouver(sel);
      el.focus();
      el.value = valeur;
      el.dispatchEvent(new Event(el.tagName === 'SELECT' ? 'change' : 'input', { bubbles: true }));
      el.dispatchEvent(new Event('blur', { bubbles: true }));
    },
    choisir(sel, texte) {
      const el = this.trouver(sel);
      const option = [...el.options].find((o) => o.textContent.replace(/\\s+/g, ' ').trim().includes(texte));
      if (!option) throw new Error('Option « ' + texte + ' » introuvable dans ' + sel);
      el.value = option.value;
      el.dispatchEvent(new Event('change', { bubbles: true }));
    },
    texte(sel) {
      return document.querySelector(sel)?.textContent.replace(/\\s+/g, ' ').trim() ?? null;
    },
    textes(sel) {
      return [...document.querySelectorAll(sel)].map((e) => e.textContent.replace(/\\s+/g, ' ').trim());
    },
  };
`;

export class Page {
  #ws;
  #seq = 0;
  #attentes = new Map();
  /** Erreurs JavaScript et `console.error` relevées dans la page. */
  erreursConsole = [];

  constructor(ws, dossierCaptures) {
    this.#ws = ws;
    this.dossierCaptures = dossierCaptures;
    ws.addEventListener("message", (m) => {
      const msg = JSON.parse(m.data);
      if (msg.id && this.#attentes.has(msg.id)) {
        this.#attentes.get(msg.id)(msg);
        this.#attentes.delete(msg.id);
      } else if (msg.method === "Runtime.exceptionThrown") {
        this.erreursConsole.push(msg.params.exceptionDetails?.exception?.description ?? "Exception");
      } else if (msg.method === "Runtime.consoleAPICalled" && msg.params.type === "error") {
        this.erreursConsole.push(msg.params.args.map((a) => a.value ?? a.description).join(" "));
      }
    });
  }

  cdp(method, params = {}) {
    return new Promise((ok) => {
      const id = ++this.#seq;
      this.#attentes.set(id, ok);
      this.#ws.send(JSON.stringify({ id, method, params }));
    });
  }

  /** Évalue une expression dans la page et renvoie sa valeur (les promesses sont attendues). */
  async js(expression) {
    const r = await this.cdp("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
    const details = r.result?.exceptionDetails;
    if (details) throw new Error(details.exception?.description ?? details.text);
    return r.result?.result?.value;
  }

  /** Attend qu'une expression devienne vraie. */
  async attendre(expression, { delai = 5000, message } = {}) {
    const fin = Date.now() + delai;
    for (;;) {
      try {
        if (await this.js(`!!(${expression})`)) return;
      } catch {
        // L'élément peut ne pas encore exister : on réessaie.
      }
      if (Date.now() > fin) throw new Error(message ?? `Délai dépassé en attendant : ${expression}`);
      await pause(100);
    }
  }

  /**
   * Charge une route de l'application (rechargement complet de la page).
   * Avec `{ strict: false }`, accepte une redirection (ex. vers l'assistant de démarrage).
   */
  async aller(chemin, { strict = true } = {}) {
    await this.js(`location.href = ${JSON.stringify(chemin)}`);
    await pause(300);
    if (strict) {
      await this.attendre(`document.readyState === 'complete' && location.pathname === ${JSON.stringify(chemin)}`, {
        delai: 15000,
      });
      await this.attendre(`document.querySelector('app-shell main')`, { delai: 15000 });
    } else {
      await this.attendre(`document.readyState === 'complete' && document.querySelector('app-shell main, app-assistant')`, {
        delai: 15000,
      });
    }
    await pause(400);
  }

  cliquer(selecteur) {
    return this.js(`__e2e.trouver(${JSON.stringify(selecteur)}).click()`);
  }

  cliquerTexte(selecteur, texte) {
    return this.js(`__e2e.trouverTexte(${JSON.stringify(selecteur)}, ${JSON.stringify(texte)}).click()`);
  }

  saisir(selecteur, valeur) {
    return this.js(`__e2e.saisir(${JSON.stringify(selecteur)}, ${JSON.stringify(valeur)})`);
  }

  /** Choisit l'option d'une liste déroulante d'après son libellé (valeurs Angular `[ngValue]`). */
  choisir(selecteur, texte) {
    return this.js(`__e2e.choisir(${JSON.stringify(selecteur)}, ${JSON.stringify(texte)})`);
  }

  texte(selecteur) {
    return this.js(`__e2e.texte(${JSON.stringify(selecteur)})`);
  }

  textes(selecteur) {
    return this.js(`__e2e.textes(${JSON.stringify(selecteur)})`);
  }

  async capture(nom) {
    const r = await this.cdp("Page.captureScreenshot", { format: "png" });
    mkdirSync(this.dossierCaptures, { recursive: true });
    const chemin = join(this.dossierCaptures, `${nom}.png`);
    writeFileSync(chemin, Buffer.from(r.result.data, "base64"));
    return chemin;
  }

  fermer() {
    this.#ws.close();
  }
}

export const pause = (ms) => new Promise((ok) => setTimeout(ok, ms));

/** Se connecte à la page principale exposée sur le port de débogage. */
export async function connecter({ port = 9223, dossierCaptures }) {
  const cibles = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
  const cible = cibles.find((c) => c.type === "page");
  if (!cible) throw new Error("Aucune page trouvée sur le port de débogage.");
  const ws = new WebSocket(cible.webSocketDebuggerUrl);
  await new Promise((ok, ko) => {
    ws.addEventListener("open", ok);
    ws.addEventListener("error", ko);
  });
  const page = new Page(ws, dossierCaptures);
  await page.cdp("Runtime.enable");
  await page.cdp("Page.enable");
  await page.cdp("Page.addScriptToEvaluateOnNewDocument", { source: AIDES_PAGE });
  await page.js(AIDES_PAGE);
  return page;
}
