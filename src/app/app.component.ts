import { Component } from "@angular/core";
import { RouterOutlet } from "@angular/router";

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
export class AppComponent {}
