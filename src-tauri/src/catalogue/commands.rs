use tauri::State;

use super::model::{ArticleDetail, ArticleDuFournisseur, ArticleResume, SaisieArticle};
use super::prix::{self, ContextePrix, DetailPrix, PrixDuCatalogue, PrixPropose};
use super::eco::{self, EcoContribution};
use super::proprietes::{self, Propriete};
use super::regles::{self, RegleDePrix};
use super::repo;
use crate::db::Db;
use crate::error::Resultat;

#[tauri::command]
pub async fn lister_articles(db: State<'_, Db>, inclure_archives: Option<bool>) -> Resultat<Vec<ArticleResume>> {
    repo::lister(&*db.connexion()?, inclure_archives.unwrap_or(false))
}

#[tauri::command]
pub async fn lire_article(db: State<'_, Db>, id: i64) -> Resultat<ArticleDetail> {
    repo::lire(&*db.connexion()?, id)
}

#[tauri::command]
pub async fn creer_article(db: State<'_, Db>, article: SaisieArticle) -> Resultat<ArticleDetail> {
    repo::creer(&mut *db.connexion()?, article)
}

#[tauri::command]
pub async fn modifier_article(db: State<'_, Db>, id: i64, article: SaisieArticle) -> Resultat<ArticleDetail> {
    repo::modifier(&mut *db.connexion()?, id, article)
}

#[tauri::command]
pub async fn archiver_article(db: State<'_, Db>, id: i64) -> Resultat<()> {
    repo::archiver(&mut *db.connexion()?, id)
}

#[tauri::command]
pub async fn restaurer_article(db: State<'_, Db>, id: i64) -> Resultat<()> {
    repo::restaurer(&mut *db.connexion()?, id)
}

#[tauri::command]
pub async fn lister_articles_fournisseur(db: State<'_, Db>, fournisseur_id: i64) -> Resultat<Vec<ArticleDuFournisseur>> {
    repo::lister_du_fournisseur(&*db.connexion()?, fournisseur_id)
}

/// Prix proposé pour un article, un client et une quantité (millièmes).
#[tauri::command]
pub async fn proposer_prix(
    db: State<'_, Db>,
    article_id: i64,
    contexte: ContextePrix,
    quantite: i64,
) -> Resultat<PrixPropose> {
    prix::proposer(&*db.connexion()?, article_id, &contexte, quantite)
}

#[tauri::command]
pub async fn lister_prix_particuliers(
    db: State<'_, Db>,
    tarif_id: Option<i64>,
    en_cours: Option<bool>,
) -> Resultat<Vec<PrixDuCatalogue>> {
    prix::lister(&*db.connexion()?, tarif_id, en_cours.unwrap_or(false))
}

/// Prix proposé et ce qui y a conduit (« Pourquoi ce prix ? » du simulateur).
#[tauri::command]
pub async fn detailler_prix(db: State<'_, Db>, article_id: i64, contexte: ContextePrix, quantite: i64) -> Resultat<DetailPrix> {
    prix::detailler(&*db.connexion()?, article_id, &contexte, quantite)
}

#[tauri::command]
pub async fn lister_regles_prix(db: State<'_, Db>) -> Resultat<Vec<RegleDePrix>> {
    regles::lister(&*db.connexion()?, false)
}

#[tauri::command]
pub async fn enregistrer_regle_prix(db: State<'_, Db>, regle: RegleDePrix) -> Resultat<i64> {
    regles::enregistrer(&mut *db.connexion()?, regle)
}

#[tauri::command]
pub async fn supprimer_regle_prix(db: State<'_, Db>, id: i64) -> Resultat<()> {
    regles::supprimer(&mut *db.connexion()?, id)
}

#[tauri::command]
pub async fn lister_regles_validation(db: State<'_, Db>) -> Resultat<Vec<regles::RegleValidation>> {
    regles::lister_validation(&*db.connexion()?, false)
}

#[tauri::command]
pub async fn enregistrer_regle_validation(db: State<'_, Db>, regle: regles::RegleValidation) -> Resultat<i64> {
    regles::enregistrer_validation(&mut *db.connexion()?, regle)
}

#[tauri::command]
pub async fn supprimer_regle_validation(db: State<'_, Db>, id: i64) -> Resultat<()> {
    regles::supprimer_validation(&mut *db.connexion()?, id)
}

#[tauri::command]
pub async fn lister_proprietes(db: State<'_, Db>) -> Resultat<Vec<Propriete>> {
    proprietes::lister(&*db.connexion()?)
}

#[tauri::command]
pub async fn enregistrer_propriete(db: State<'_, Db>, propriete: Propriete) -> Resultat<i64> {
    proprietes::enregistrer(&mut *db.connexion()?, propriete)
}

#[tauri::command]
pub async fn supprimer_propriete(db: State<'_, Db>, id: i64) -> Resultat<()> {
    proprietes::supprimer(&mut *db.connexion()?, id)
}

#[tauri::command]
pub async fn lister_eco_contributions(db: State<'_, Db>) -> Resultat<Vec<EcoContribution>> {
    eco::lister(&*db.connexion()?)
}

#[tauri::command]
pub async fn enregistrer_eco_contribution(db: State<'_, Db>, ligne: EcoContribution) -> Resultat<i64> {
    let mut conn = db.connexion()?;
    let tx = conn.transaction()?;
    let id = eco::enregistrer_trace(&tx, ligne)?;
    tx.commit()?;
    Ok(id)
}

#[tauri::command]
pub async fn supprimer_eco_contribution(db: State<'_, Db>, id: i64) -> Resultat<()> {
    eco::supprimer(&mut *db.connexion()?, id)
}

// --- Opérations sur les prix (étape U6) -------------------------------------------------------

use super::operations_prix::{self, Apercu, BilanAnnulation, OperationPrix, SaisieOperation};
use crate::sauvegarde::EtatSauvegarde;

/// Ce qu'une opération changerait, sans rien écrire.
#[tauri::command]
pub async fn apercu_operation_prix(db: State<'_, Db>, saisie: SaisieOperation) -> Resultat<Apercu> {
    operations_prix::apercu(&*db.connexion()?, &saisie)
}

/// Enregistre une opération : appliquée tout de suite (après une copie de la base) si sa date
/// est aujourd'hui, programmée sinon.
#[tauri::command]
pub async fn creer_operation_prix(db: State<'_, Db>, etat: State<'_, EtatSauvegarde>, saisie: SaisieOperation) -> Resultat<OperationPrix> {
    operations_prix::creer(&mut *db.connexion()?, saisie, Some(&etat.sauvegardes_defaut()))
}

#[tauri::command]
pub async fn lister_operations_prix(db: State<'_, Db>) -> Resultat<Vec<OperationPrix>> {
    operations_prix::lister(&*db.connexion()?)
}

#[tauri::command]
pub async fn lire_operation_prix(db: State<'_, Db>, id: i64) -> Resultat<OperationPrix> {
    operations_prix::lire(&*db.connexion()?, id)
}

/// « Appliquer maintenant » une opération programmée.
#[tauri::command]
pub async fn appliquer_operation_prix(db: State<'_, Db>, etat: State<'_, EtatSauvegarde>, id: i64) -> Resultat<OperationPrix> {
    operations_prix::appliquer(&mut *db.connexion()?, id, Some(&etat.sauvegardes_defaut()))
}

/// Annule une opération : programmée, supprimée ; appliquée, ses prix reviennent s'ils n'ont
/// pas changé depuis.
#[tauri::command]
pub async fn annuler_operation_prix(db: State<'_, Db>, id: i64) -> Resultat<BilanAnnulation> {
    operations_prix::annuler(&mut *db.connexion()?, id)
}
