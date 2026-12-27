import { HttpClient, HttpHeaders } from '@angular/common/http';
import { Injectable, inject, signal } from '@angular/core';
import { tap } from 'rxjs';

interface LoggedIn {
  token: string;
  role: string;
}

@Injectable({ providedIn: 'root' })
export class AuthService {
  private readonly http = inject(HttpClient);

  // Kept in memory only: reloading the page signs you out.
  readonly session = signal<LoggedIn | null>(null);

  login(email: string, password: string) {
    return this.http
      .post<LoggedIn>('/auth/login', { email, password })
      .pipe(tap((session) => this.session.set(session)));
  }

  logout(): void {
    const session = this.session();
    this.session.set(null);
    if (session) {
      const headers = new HttpHeaders({ Authorization: `Bearer ${session.token}` });
      // The page is already signed out, so a failure here changes nothing on screen.
      this.http.post('/auth/logout', null, { headers }).subscribe({ error: () => {} });
    }
  }
}