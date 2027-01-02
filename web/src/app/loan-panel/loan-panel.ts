import { CurrencyPipe, DatePipe } from '@angular/common';
import { HttpErrorResponse } from '@angular/common/http';
import { Component, inject, input, output, signal } from '@angular/core';
import { Router } from '@angular/router';
import { ApplicationRow, ApplicationsService, ScheduleRow } from '../applications.service';
import { AuthService } from '../auth.service';
import { PaymentPanel } from '../payment-panel/payment-panel';

/** Release button and repayment schedule for one approved application. */
@Component({
  selector: 'app-loan-panel',
  imports: [CurrencyPipe, DatePipe, PaymentPanel],
  templateUrl: './loan-panel.html',
  styleUrl: './loan-panel.scss',
})
export class LoanPanel {
  readonly row = input.required<ApplicationRow>();
  readonly released = output<void>();

  private readonly api = inject(ApplicationsService);
  private readonly auth = inject(AuthService);
  private readonly router = inject(Router);

  protected readonly schedule = signal<ScheduleRow[] | null>(null);
  protected readonly busy = signal(false);
  protected readonly error = signal('');

  release(): void {
    // Releasing cannot be undone, so ask first.
    if (!confirm(`Release the loan for application ${this.row().id}?`)) {
      return;
    }
    this.error.set('');
    this.busy.set(true);
    this.api.release(this.token(), this.row().id).subscribe({
      next: () => {
        this.busy.set(false);
        this.released.emit();
      },
      error: (e: HttpErrorResponse) => this.fail(e),
    });
  }

  toggle(): void {
    if (this.schedule()) {
      this.schedule.set(null);
      return;
    }
    this.error.set('');
    this.api.schedule(this.token(), this.row().id).subscribe({
      next: (rows) => this.schedule.set(rows),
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
      // Someone else released it first, so reload the list.
      this.released.emit();
    } else {
      this.error.set('Request failed. Is the API running?');
    }
  }
}