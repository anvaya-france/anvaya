import {
  ChangeDetectionStrategy,
  Component,
  ElementRef,
  inject,
  signal,
  viewChild,
} from "@angular/core";
import { takeUntilDestroyed } from "@angular/core/rxjs-interop";
import { NavigationEnd, Router, RouterOutlet } from "@angular/router";
import { filter } from "rxjs";

import { ClippyOverlayComponent } from "../shared/clippy/clippy-overlay.component";
import { ClippyWidgetComponent } from "../shared/clippy/clippy-widget.component";
import { SidebarComponent } from "./sidebar.component";
import { TopbarComponent } from "./topbar.component";

/** Structure de l'application : menu latéral + barre supérieure + contenu routé. */
@Component({
  selector: "app-shell",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RouterOutlet, SidebarComponent, TopbarComponent, ClippyWidgetComponent, ClippyOverlayComponent],
  templateUrl: "./shell.component.html",
})
export class ShellComponent {
  /** Menu ouvert en mode tiroir (écrans étroits uniquement). */
  protected readonly sidebarOpen = signal(false);
  private readonly main = viewChild.required<ElementRef<HTMLElement>>("main");

  constructor() {
    inject(Router)
      .events.pipe(
        filter((e) => e instanceof NavigationEnd),
        takeUntilDestroyed(),
      )
      .subscribe(() => {
        this.sidebarOpen.set(false);
        this.main().nativeElement.scrollTop = 0;
      });
  }
}
