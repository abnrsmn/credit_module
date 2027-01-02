import { CurrencyPipe } from '@angular/common';
import { HttpErrorResponse } from '@angular/common/http';
import { Component, inject, input, signal } from '@angular/core';
import { Router } from '@angular/router';
import { ApplicationsService, PaymentHistory } from '../applications.service';
import { AuthService } from '../auth.service';

/** Payment history and entry form for one released loan. */
@Component({
  selector: 'app-payment-panel',
  imports: [CurrencyPipe],
  templateUrl: './payment-panel.html',
  styleUrl: './payment-panel.scss',
})
export class PaymentPanel {
  readonly applicationId = input.required<number>();

  private readonly api = inject(ApplicationsService);
  private readonly auth = inject(AuthService);
  private readonly router = inject(Router);

  protected readonly history = signal<PaymentHistory | null>(null);
  protected readonly busy = signal(false);
  protected readonly error = signal('');

  toggle(): void {
    if (this.history()) {
      this.history.set(null);
      return;
    }
    this.error.set('');
    this.load();
  }

  pay(form: HTMLFormElement, amountText: string, reference: string): void {
    const amount = Number(amountText);
    if (!(amount > 0) || !reference.trim()) {
      this.error.set('Enter an amount and a reference');
      return;
    }
    this.error.set('');
    this.busy.set(true);
    this.api.pay(this.token(), this.applicationId(), amount, reference).subscribe({
      next: () => {
        this.busy.set(false);
        // Cleared only after success, so a failed payment can be corrected.
        form.reset();
        this.load();
      },
      error: (e: HttpErrorResponse) => this.fail(e),
    });
  }

  private load(): void {
    this.api.payments(this.token(), this.applicationId()).subscribe({
      next: (history) => this.history.set(history),
      error: (e: HttpErrorResponse) => this.fail(e),
    });
  }

  private token(): string {
    return this.auth.session()?.token ?? '';
  }

  private fail(e: HttpErrorResponse): void {
    this.busy.set(false);
    if (e.status === 401) {
      this.auth.logout();
      this.router.navigateByUrl('/login');
    } else if (e.status === 409) {
      this.error.set('That reference was already used');
    } else if (e.status === 422) {
      this.error.set('Payment not accepted. Is it more than what is owed?');
    } else {
      this.error.set('Request failed. Is the API running?');
    }
  }
}