import { inject } from '@angular/core';
import { CanActivateFn, Router } from '@angular/router';
import { AuthService } from './auth.service';

/** Sends visitors who are not signed in to the login page. */
export const signedIn: CanActivateFn = () =>
  inject(AuthService).session() ? true : inject(Router).parseUrl('/login');