import { DOCUMENT } from "@angular/common";
import { Component, DestroyRef, inject } from "@angular/core";
import { Router, RouterOutlet } from "@angular/router";

import { coordonnerDemarrage } from "./core/demarrage";
import { CLE_SOCIETE_OUVERTE } from "./core/societes/societes.service";
import { ConfirmationComponent } from "./shared/ui/confirmation";
import { NotificationService, NotificationsComponent } from "./shared/ui/notifications";

@Component({
  selector: "app-root",
  imports: [RouterOutlet, NotificationsComponent, ConfirmationComponent],
  template: `
    <router-outlet />
    <app-notifications />
    <app-confirmation />
  `,
})
export class AppComponent {
  constructor() {
    const annuler = coordonnerDemarrage(inject(Router), inject(DOCUMENT));
    inject(DestroyRef).onDestroy(annuler);
    // Après un changement de société (rechargement) : « « <nom> » est ouverte. », assistant compris.
    const message = sessionStorage.getItem(CLE_SOCIETE_OUVERTE);
    if (message !== null) {
      sessionStorage.removeItem(CLE_SOCIETE_OUVERTE);
      inject(NotificationService).succes(message);
    }
  }
}
