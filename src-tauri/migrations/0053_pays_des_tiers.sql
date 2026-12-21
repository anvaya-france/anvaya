-- Clients et fournisseurs établis hors de France (docs/tiers.md).
--
-- 1. Les pays des adresses s'enregistrent par leur code ISO 3166-1 alpha-2 (« FR », « RO »).
--    `anvaya_pays_iso` est la fonction Rust `commun::pays::code_iso`, déclarée par `db::migrer` :
--    elle reconnaît les codes et les noms en français, en anglais et en espagnol. Un nom non
--    reconnu reste tel quel ; le formulaire demande de choisir le pays dans la liste.
UPDATE adresses SET pays = coalesce(anvaya_pays_iso(pays), pays);

-- 2. Pays d'établissement du tiers, repris de son adresse principale (France sans adresse), et
--    numéro d'identification de l'entreprise hors de France (CUI roumain, numéro BCE belge…) :
--    le SIRET reste réservé aux entreprises françaises.
ALTER TABLE clients ADD COLUMN pays TEXT NOT NULL DEFAULT 'FR';
ALTER TABLE clients ADD COLUMN identifiant_entreprise TEXT;
ALTER TABLE fournisseurs ADD COLUMN pays TEXT NOT NULL DEFAULT 'FR';
ALTER TABLE fournisseurs ADD COLUMN identifiant_entreprise TEXT;

UPDATE clients SET pays = coalesce(
    (SELECT a.pays FROM adresses a WHERE a.client_id = clients.id AND a.type = 'principale' AND trim(a.pays) <> ''), 'FR');
UPDATE fournisseurs SET pays = coalesce(
    (SELECT a.pays FROM adresses a WHERE a.fournisseur_id = fournisseurs.id AND a.type = 'principale' AND trim(a.pays) <> ''), 'FR');

-- 3. Figés sur les documents, comme le SIRET : le pays du client (son circuit de facture
--    électronique ne dépend plus d'une adresse de facturation présente) et son identifiant.
--    Les documents émis gardent ces colonnes vides : leur contenu scellé ne change pas.
ALTER TABLE documents_vente ADD COLUMN client_pays TEXT;
ALTER TABLE documents_vente ADD COLUMN client_identifiant TEXT;
ALTER TABLE documents_achat ADD COLUMN fournisseur_identifiant TEXT;
