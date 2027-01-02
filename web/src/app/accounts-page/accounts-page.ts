import { CurrencyPipe } from '@angular/common';
import { HttpErrorResponse } from '@angular/common/http';
import { Component, inject, signal } from '@angular/core';
import { Router } from '@angular/router';
import { ApplicationsService, TrialBalance } from '../applications.service';
import { AuthService } from '../auth.service';

const NAMES: Record<string, string> = {
  cash: 'Cash',
  loans_receivable: 'Loans receivable',
  interest_income: 'Interest income',
};

@Component({
  selector: 'app-accounts-page',
  imports: [CurrencyPipe],
  templateUrl: './accounts-page.html',
  styleUrl: './accounts-page.scss',
})
export class AccountsPage {
  private readonly api = inject(ApplicationsService);
  private readonly auth = inject(AuthService);
  private readonly router = inject(Router);

  protected readonly report = signal<TrialBalance | null>(null);
  protected readonly error = signal('');

  constructor() {
    this.load();
  }

  load(): void {
    this.error.set('');
    this.api.accounts(this.auth.session()?.token ?? '').subscribe({
      next: (report) => this.report.set(report),
      error: (e: HttpErrorResponse) => this.fail(e),
    });
  }

  protected name(account: string): string {
    return NAMES[account] ?? account;
  }

  private fail(e: HttpErrorResponse): void {
    if (e.status === 401) {
      this.auth.logout();
      this.router.navigateByUrl('/login');
    } else if (e.status === 403) {
      this.error.set('Your account is not an analyst');
    } else {
      this.error.set('Request failed. Are the API and identity running?');
    }
  }
}