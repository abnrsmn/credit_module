import { CurrencyPipe, PercentPipe } from '@angular/common';
import { HttpErrorResponse } from '@angular/common/http';
import { Component, inject, signal } from '@angular/core';
import { Router } from '@angular/router';
import { ApplicationRow, ApplicationsService } from '../applications.service';
import { AuthService } from '../auth.service';
import { LoanPanel } from '../loan-panel/loan-panel';

@Component({
  selector: 'app-analyst-page',
  imports: [CurrencyPipe, PercentPipe, LoanPanel],
  templateUrl: './analyst-page.html',
  styleUrl: './analyst-page.scss',
})
export class AnalystPage {
  private readonly api = inject(ApplicationsService);
  private readonly auth = inject(AuthService);
  private readonly router = inject(Router);

  protected readonly rows = signal<ApplicationRow[] | null>(null);
  protected readonly error = signal('');

  constructor() {
    this.load();
  }

  load(): void {
    this.error.set('');
    this.api.list(this.token()).subscribe({
      next: (rows) => this.rows.set(rows),
      error: (e: HttpErrorResponse) => this.fail(e),
    });
  }

  decide(id: number, outcome: 'approve' | 'decline', reason: string): void {
    if (!reason.trim()) {
      this.error.set(`Type a reason for application ${id}`);
      return;
    }
    this.api.review(this.token(), id, outcome, reason).subscribe({
      next: () => this.load(),
      error: (e: HttpErrorResponse) => this.fail(e),
    });
  }

  private token(): string {
    return this.auth.session()?.token ?? '';
  }

  private fail(e: HttpErrorResponse): void {
    if (e.status === 401) {
      // The session expired or was ended.
      this.auth.logout();
      this.router.navigateByUrl('/login');
    } else if (e.status === 403) {
      this.error.set('Your account is not an analyst');
    } else if (e.status === 409) {
      this.load();
      this.error.set('Someone already decided that application');
    } else {
      this.error.set('Request failed. Are the API and identity running?');
    }
  }
}