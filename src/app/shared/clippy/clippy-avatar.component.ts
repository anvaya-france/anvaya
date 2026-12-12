import { ChangeDetectionStrategy, Component, input } from "@angular/core";

export type HumeurClippy = "idle" | "thinking" | "happy" | "alert";

/**
 * Mascotte Clippy vectorielle expressive :
 * - variante "mascotte" : le vrai trombone métallique animé (utilisé directement comme bouton flottant) ;
 * - variante "icone" : version compacte lisible en petit format (en-tête du chat et overlay).
 */
@Component({
  selector: "app-clippy-avatar",
  changeDetection: ChangeDetectionStrategy.OnPush,
  styles: `
    @keyframes clippy-blink {
      0%, 92%, 100% { transform: scaleY(1); }
      96% { transform: scaleY(0.12); }
    }
    @keyframes clippy-look {
      0%, 100% { transform: translateX(-1.3px); }
      50% { transform: translateX(1.3px); }
    }
    @keyframes clippy-float {
      0%, 100% { transform: translateY(0) rotate(0deg); }
      50% { transform: translateY(-2.5px) rotate(-1.5deg); }
    }
    .mascotte-corps {
      transform-origin: 32px 38px;
      animation: clippy-float 3.8s ease-in-out infinite;
    }
    .yeux-idle {
      transform-origin: 50% 42%;
      animation: clippy-blink 4.6s infinite;
    }
    .pupilles-think {
      animation: clippy-look 1.1s ease-in-out infinite;
    }
    @media (prefers-reduced-motion: reduce) {
      .mascotte-corps, .yeux-idle, .pupilles-think { animation: none; }
    }
  `,
  template: `
    @if (variante() === "mascotte") {
      <svg viewBox="0 0 64 68" class="size-full overflow-visible" fill="none" aria-hidden="true">
        <defs>
          <linearGradient [attr.id]="'clippy-bleu-' + uid" x1="0" y1="0" x2="1" y2="1">
            <stop offset="0%" stop-color="#60a5fa" />
            <stop offset="100%" stop-color="#1d4ed8" />
          </linearGradient>
          <filter [attr.id]="'clippy-ombre-' + uid" x="-20%" y="-15%" width="140%" height="140%">
            <feDropShadow dx="0" dy="3" stdDeviation="2.5" flood-color="#1e3a8a" flood-opacity="0.24" />
          </filter>
        </defs>

        <!-- Ombre au sol douce -->
        <ellipse cx="32" cy="64" rx="14" ry="2.8" fill="#1e3a8a" opacity="0.16" />

        <g class="mascotte-corps" [attr.filter]="'url(#clippy-ombre-' + uid + ')'">
          <!-- Trombone bleu dégradé (design du site anvaya) -->
          <path
            d="M23 45V19a9 9 0 0 1 18 0v26a13 13 0 0 1-26 0V23"
            fill="none"
            [attr.stroke]="'url(#clippy-bleu-' + uid + ')'"
            stroke-width="5.2"
            stroke-linecap="round"
          />
          <path
            d="M28 43V21a4 4 0 0 1 8 0v20"
            fill="none"
            stroke="#93c5fd"
            stroke-width="2.1"
            stroke-linecap="round"
            opacity="0.8"
          />

          <!-- Yeux expressifs -->
          @if (humeur() === "happy") {
            <path d="M22 25.5c1.5-2.6 5.5-2.6 7 0" stroke="#1e3a8a" stroke-width="2.2" stroke-linecap="round" />
            <path d="M35 25.5c1.5-2.6 5.5-2.6 7 0" stroke="#1e3a8a" stroke-width="2.2" stroke-linecap="round" />
          } @else {
            <g [class.yeux-idle]="humeur() === 'idle'">
              <ellipse cx="26" cy="24" rx="4.7" ry="5.7" fill="#ffffff" stroke="#1e3a8a" stroke-width="1.7" />
              <ellipse cx="38" cy="24" rx="4.7" ry="5.7" fill="#ffffff" stroke="#1e3a8a" stroke-width="1.7" />
              <g [class.pupilles-think]="humeur() === 'thinking'">
                <circle cx="27" cy="24.5" r="2.2" fill="#0f172a" />
                <circle cx="39" cy="24.5" r="2.2" fill="#0f172a" />
                <circle cx="27.8" cy="23.4" r="0.75" fill="#ffffff" />
                <circle cx="39.8" cy="23.4" r="0.75" fill="#ffffff" />
              </g>
            </g>
          }

          <!-- Sourcils expressifs -->
          @if (humeur() === "thinking") {
            <path d="M21 16.5Q26 14 30 16" fill="none" stroke="#1e3a8a" stroke-width="2" stroke-linecap="round" />
            <path d="M34 14.5Q38 12.5 43 15.5" fill="none" stroke="#1e3a8a" stroke-width="2" stroke-linecap="round" />
          } @else if (humeur() === "alert") {
            <path d="M21 15 30 17.8" fill="none" stroke="#be123c" stroke-width="2.1" stroke-linecap="round" />
            <path d="M43 15 34 17.8" fill="none" stroke="#be123c" stroke-width="2.1" stroke-linecap="round" />
          } @else {
            <path d="M21 16.5Q26 14 30 16" fill="none" stroke="#1e3a8a" stroke-width="1.9" stroke-linecap="round" />
            <path d="M34 16Q38 14 43 16.5" fill="none" stroke="#1e3a8a" stroke-width="1.9" stroke-linecap="round" />
          }
        </g>
      </svg>
    } @else {
      <svg viewBox="0 0 24 24" class="size-full" fill="none" aria-hidden="true">
        <!-- Trombone stylisé compact -->
        <path
          d="M16.8 6.4v8.7a4.8 4.8 0 0 1-9.6 0V6.8a3.2 3.2 0 0 1 6.4 0v7.6a1.6 1.6 0 0 1-3.2 0V7.9"
          stroke="currentColor"
          stroke-width="2"
          stroke-linecap="round"
          stroke-linejoin="round"
        />

        <!-- Sourcils expressifs -->
        @if (humeur() === "thinking") {
          <path d="M7.6 8.1c.7-.7 1.7-.9 2.5-.5" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" />
          <path d="M13.8 7.2c.9-.5 1.9-.3 2.6.4" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" />
        } @else if (humeur() === "alert") {
          <path d="M7.8 7.5 10.2 8.4" stroke="currentColor" stroke-width="1.35" stroke-linecap="round" />
          <path d="M16.2 7.5 13.8 8.4" stroke="currentColor" stroke-width="1.35" stroke-linecap="round" />
        }

        <!-- Yeux -->
        @if (humeur() === "happy") {
          <path d="M8.1 10.7c.5-.8 1.5-.8 2 0" stroke="currentColor" stroke-width="1.45" stroke-linecap="round" />
          <path d="M13.9 10.7c.5-.8 1.5-.8 2 0" stroke="currentColor" stroke-width="1.45" stroke-linecap="round" />
        } @else {
          <g [class.yeux-idle]="humeur() === 'idle'">
            <ellipse cx="9.2" cy="10.4" rx="1.65" ry="1.95" fill="#ffffff" stroke="currentColor" stroke-width="1.15" />
            <ellipse cx="14.8" cy="10.4" rx="1.65" ry="1.95" fill="#ffffff" stroke="currentColor" stroke-width="1.15" />
            <g [class.pupilles-think]="humeur() === 'thinking'">
              <circle cx="9.4" cy="10.5" r="0.72" fill="currentColor" />
              <circle cx="15" cy="10.5" r="0.72" fill="currentColor" />
            </g>
          </g>
        }
      </svg>
    }
  `,
})
export class ClippyAvatarComponent {
  private static nextId = 0;
  readonly humeur = input<HumeurClippy>("idle");
  readonly variante = input<"icone" | "mascotte">("icone");
  protected readonly uid = ++ClippyAvatarComponent.nextId;
}
