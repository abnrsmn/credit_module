import { HttpErrorResponse } from '@angular/common/http';
import { Component, inject, signal } from '@angular/core';
import { Router } from '@angular/router';
import { AuthService } from '../auth.service';

@Component({
  selector: 'app-login-page',
  templateUrl: './login-page.html',
  styleUrl: '../analyst-page/analyst-page.scss',
})
export class LoginPage {
  private readonly auth = inject(AuthService);
  private readonly router = inject(Router);

  protected readonly error = signal('');

  signIn(email: string, password: string): void {
    this.error.set('');
    this.auth.login(email, password).subscribe({
      next: () => this.router.navigateByUrl('/analyst'),
      error: (e: HttpErrorResponse) =>
        this.error.set(
          e.status === 401 ? 'Wrong email or password' : 'Sign in failed. Is identity running?',
        ),
    });
  }
}
