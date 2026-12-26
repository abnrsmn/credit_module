import { CurrencyPipe, PercentPipe } from '@angular/common';
import { HttpErrorResponse } from '@angular/common/http';
import { Component, inject, signal } from '@angular/core';
import { ApplicationRow, ApplicationsService } from '../applications.service';

@Component({
  selector: 'app-analyst-page',
  imports: [CurrencyPipe, PercentPipe],
  templateUrl: './analyst-page.html',
  styleUrl: './analyst-page.scss',
})
export class AnalystPage {
  private readonly api = inject(ApplicationsService);

  // Kept in memory only: reloading the page signs you out.
  private token = '';
  protected readonly rows = signal<ApplicationRow[] | null>(null);
  protected readonly error = signal('');

  signIn(token: string): void {
    this.token = token.trim();
    this.load();
  }

  load(): void {
    this.error.set('');
    this.api.list(this.token).subscribe({
      next: (rows) => this.rows.set(rows),
      error: (e: HttpErrorResponse) => this.fail(e),
    });
  }

  decide(id: number, outcome: 'approve' | 'decline', reason: string): void {
    if (!reason.trim()) {
      this.error.set(`Type a reason for application ${id}`);
      return;
    }
    this.api.review(this.token, id, outcome, reason).subscribe({
      next: () => this.load(),
      error: (e: HttpErrorResponse) => this.fail(e),
    });
  }

  private fail(e: HttpErrorResponse): void {
    if (e.status === 401) {
      this.rows.set(null);
      this.error.set('Wrong token');
    } else if (e.status === 409) {
      this.load();
      this.error.set('Someone already decided that application');
    } else {
      this.error.set('Request failed. Is the API running?');
    }
  }
}