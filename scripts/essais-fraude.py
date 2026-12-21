"""Essais de fraude sur des copies d'une base anvaya, comme avec un éditeur SQLite : retirer les
protections (déclencheurs), modifier les données, et parfois remettre les protections à
l'identique. Une copie par fraude ; la base d'origine n'est jamais modifiée (docs/conformite.md
« Essais de fraude »).

  1. Base de démonstration : ANVAYA_BASE_FABRIQUEE=demo.db cargo test --lib fabriquer_base_de_demonstration -- --ignored
  2. python -I scripts/essais-fraude.py demo.db copies
  3. Pour chaque copie : ANVAYA_BASE_A_VERIFIER=copies/<nom>.db cargo test --lib verifier_une_base -- --ignored --nocapture
"""
import os
import shutil
import sqlite3
import sys

source, sortie = sys.argv[1], sys.argv[2]


def sans_protections(c):
    """Retire tous les déclencheurs et rend leur SQL, pour les remettre à l'identique."""
    declencheurs = c.execute("SELECT name, sql FROM sqlite_master WHERE type = 'trigger' ORDER BY rowid").fetchall()
    for nom, _ in declencheurs:
        c.execute(f'DROP TRIGGER "{nom}"')
    return declencheurs


def facture(c, numero):
    return c.execute("SELECT id FROM documents_vente WHERE numero = ?", (numero,)).fetchone()[0]


def reglement(c, numero):
    return c.execute("SELECT id FROM reglements_clients WHERE numero = ?", (numero,)).fetchone()[0]


FRAUDES = {
    "a-protections-retirees": ("Protections retirées, aucune donnée changée", lambda c: None),
    "b-facture-montant": (
        "Total de la facture F2026-00002 baissé de 300 € à 200 €",
        lambda c: c.execute("UPDATE documents_vente SET total_ttc = 20000, net_a_payer = 20000, total_ht = 16667 WHERE numero = 'F2026-00002'"),
    ),
    "c-facture-ligne": (
        "Prix d'une ligne de la facture F2026-00001 baissé",
        lambda c: c.execute("UPDATE documents_vente_lignes SET prix_unitaire = prix_unitaire / 2 WHERE document_id = ?", (facture(c, "F2026-00001"),)),
    ),
    "d-facture-supprimee": (
        "Facture F2026-00003 supprimée (pièce, lignes, TVA, échéances)",
        lambda c: [
            c.execute(f"DELETE FROM {t} WHERE document_id = ?", (facture(c, "F2026-00003"),))
            for t in ("documents_vente_lignes", "documents_vente_tva", "echeances_clients")
        ]
        + [c.execute("DELETE FROM documents_vente WHERE numero = 'F2026-00003'")],
    ),
    "e-reglement-modifie": (
        "Règlement RG2026-00002 baissé de 300 € à 100 €",
        lambda c: [
            c.execute("UPDATE affectations SET montant = 10000 WHERE reglement_id = ?", (reglement(c, "RG2026-00002"),)),
            c.execute("UPDATE reglements_clients SET montant = 10000 WHERE numero = 'RG2026-00002'"),
        ],
    ),
    "f-reglement-supprime": (
        "Règlement RG2026-00004 supprimé (et ses affectations)",
        lambda c: [
            c.execute("DELETE FROM affectations WHERE reglement_id = ?", (reglement(c, "RG2026-00004"),)),
            c.execute("DELETE FROM reglements_clients WHERE numero = 'RG2026-00004'"),
        ],
    ),
    "g-journal-reecrit": (
        "Enregistrement 4 du journal réécrit (montant de la facture changé dans le contenu scellé)",
        lambda c: c.execute("UPDATE journal_scelle SET contenu = replace(contenu, '30000', '20000') WHERE numero = 4"),
    ),
    "h-journal-coupe": (
        "Fin du journal coupée (enregistrements 8 et 9 retirés, pièces gardées)",
        lambda c: c.execute("DELETE FROM journal_scelle WHERE numero >= 8"),
    ),
    "i-journal-et-pieces-coupes": (
        "Dernier règlement retiré avec son enregistrement du journal (fraude « propre » en fin de journal)",
        lambda c: [
            c.execute("DELETE FROM affectations WHERE reglement_id = ?", (reglement(c, "RG2026-00004"),)),
            c.execute("DELETE FROM reglements_clients WHERE numero = 'RG2026-00004'"),
            c.execute("DELETE FROM journal_scelle WHERE numero = 9"),
        ],
    ),
}

# Les mêmes fraudes, protections remises à l'identique ensuite (fraudeur soigneux).
REMISES = {"j-facture-montant-protections-remises": "b-facture-montant", "k-fin-coupee-protections-remises": "i-journal-et-pieces-coupes"}

os.makedirs(sortie, exist_ok=True)
essais = [(nom, description, fraude, False) for nom, (description, fraude) in FRAUDES.items()]
essais += [(nom, FRAUDES[de][0] + ", protections remises", FRAUDES[de][1], True) for nom, de in REMISES.items()]
for nom, description, fraude, remettre in essais:
    copie = os.path.join(sortie, f"{nom}.db")
    shutil.copyfile(source, copie)
    c = sqlite3.connect(copie, isolation_level=None)
    c.execute("PRAGMA foreign_keys = OFF")
    c.execute("BEGIN")
    declencheurs = sans_protections(c)
    fraude(c)
    if remettre:
        for _, sql in declencheurs:
            c.execute(sql)
    c.execute("COMMIT")
    c.close()
    print(f"{nom}\t{description}")
