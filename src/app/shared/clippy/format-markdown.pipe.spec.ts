import { describe, expect, it } from "vitest";

import { formaterMarkdownSur } from "./format-markdown.pipe";

describe("formaterMarkdownSur", () => {
  it("formate le gras, le code inline et les listes à puces", () => {
    const html = formaterMarkdownSur("Utilisez **Super PDP** avec `fr:205` :\n- Étape 1\n- Étape 2");
    expect(html).toContain("<strong");
    expect(html).toContain("Super PDP");
    expect(html).toContain("<code");
    expect(html).toContain("fr:205");
    expect(html).toContain("<ul");
    expect(html).toContain("<li>Étape 1</li>");
  });

  it("neutralise strictement toute tentative XSS", () => {
    const html = formaterMarkdownSur('<script>alert("xss")</script> <img src=x onerror="evil()">');
    expect(html).not.toContain("<script>");
    expect(html).not.toContain("<img");
    expect(html).toContain("&lt;script&gt;");
    expect(html).toContain("&lt;img");
  });

  it("fait des routes d'anvaya des liens vers l'écran, pas des autres textes", () => {
    const html = formaterMarkdownSur("Ouvrez `/factures/nouveau` puis `npm test` ou `/inconnu`.");
    expect(html).toContain('data-clippy-route="/factures/nouveau"');
    expect(html).toContain("<code");
    expect(html).not.toContain('data-clippy-route="/inconnu"');
  });
});
