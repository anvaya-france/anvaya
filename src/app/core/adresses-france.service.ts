import { Injectable } from "@angular/core";

import { appeler, baseDisponible } from "./commande";

/** Proposition d'adresse française renvoyée par la Base Adresse Nationale (Géoplateforme IGN). */
export interface PropositionAdresse {
  libelle: string;
  ligne1: string;
  codePostal: string;
  ville: string;
  contexte: string;
  typeAdresse: "housenumber" | "street" | "locality" | "municipality" | string;
}

export interface OptionsRechercheAdresse {
  codePostal?: string;
  typeFiltre?: "municipality";
}

const URL_BAN = "https://data.geopf.fr/geocodage/search";
const CACHE_MAX = 150;

/**
 * Autocomplétion des adresses de France via l'API publique de l'IGN (Base Adresse Nationale).
 * En mode desktop Tauri, passe par le proxy Rust (avec cache mémoire et timeout 3 s) ;
 * en mode navigateur dev, interroge directement la Géoplateforme. Ne bloque jamais hors ligne.
 */
@Injectable({ providedIn: "root" })
export class AdressesFranceService {
  private readonly cache = new Map<string, PropositionAdresse[]>();

  async rechercher(
    requete: string,
    options?: OptionsRechercheAdresse,
  ): Promise<PropositionAdresse[]> {
    const q = requete.trim();
    if (q.length < 3) return [];

    const cp = options?.codePostal?.trim();
    const codePostal = cp && /^\d{5}$/.test(cp) ? cp : undefined;
    const typeFiltre = options?.typeFiltre;
    const cle = `${q.toLowerCase()}|${codePostal ?? ""}|${typeFiltre ?? ""}`;
    const enCache = this.cache.get(cle);
    if (enCache) return enCache;

    try {
      const items = baseDisponible
        ? await appeler<PropositionAdresse[]>("rechercher_adresses_france", {
            requete: q,
            codePostal: codePostal ?? null,
            typeFiltre: typeFiltre ?? null,
          })
        : await this.rechercherNavigateur(q, codePostal, typeFiltre);

      if (this.cache.size >= CACHE_MAX) {
        const premiere = this.cache.keys().next().value;
        if (premiere !== undefined) this.cache.delete(premiere);
      }
      this.cache.set(cle, items);
      return items;
    } catch {
      return [];
    }
  }

  private async rechercherNavigateur(
    q: string,
    codePostal?: string,
    typeFiltre?: "municipality",
  ): Promise<PropositionAdresse[]> {
    const params = new URLSearchParams({ q, limit: "6", autocomplete: "1" });
    if (codePostal) params.set("postcode", codePostal);
    if (typeFiltre) params.set("type", typeFiltre);

    const rep = await fetch(`${URL_BAN}?${params.toString()}`, {
      signal: typeof AbortSignal !== "undefined" && "timeout" in AbortSignal ? AbortSignal.timeout(3000) : undefined,
    });
    if (!rep.ok) return [];
    const data = (await rep.json()) as {
      features?: Array<{
        properties?: {
          label?: string;
          name?: string;
          postcode?: string;
          city?: string;
          context?: string;
          type?: string;
        };
      }>;
    };
    return (data.features ?? [])
      .map((f) => f.properties)
      .filter((p): p is NonNullable<typeof p> => !!p?.label?.trim())
      .map((p) => {
        const typeAdresse = p.type ?? "street";
        return {
          libelle: p.label!.trim(),
          ligne1: typeAdresse === "municipality" ? "" : (p.name ?? "").trim(),
          codePostal: (p.postcode ?? "").trim(),
          ville: (p.city ?? "").trim(),
          contexte: (p.context ?? "").trim(),
          typeAdresse,
        };
      });
  }
}
