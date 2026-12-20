-- Une seule mention d'acceptation d'un devis : « Bon pour accord ».
-- L'e-mail de devis et le cadre de signature imprimé la demandaient déjà, alors que la mention par
-- défaut du devis demandait « Bon pour travaux ». La mention n'est remplacée que si l'utilisateur
-- ne l'a pas modifiée. Ses traductions automatiques suivent : commun::textes_standard.
UPDATE parametres_documents
SET mentions_devis = 'Devis gratuit. Date, signature et mention « Bon pour accord ».'
WHERE mentions_devis = 'Devis gratuit. Bon pour accord : date, signature et mention « Bon pour travaux ».';
