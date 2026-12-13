import { DOCUMENT } from "@angular/common";
import { Component, DestroyRef, inject } from "@angular/core";
import { Router, RouterOutlet } from "@angular/router";

import { coordonnerDemarrage } from "./core/demarrage";
import { ConfirmationComponent } from "./shared/ui/confirmation";
import { NotificationsComponent } from "./shared/ui/notifications";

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
  }
}
