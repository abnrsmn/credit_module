import { Routes } from '@angular/router';
import { AnalystPage } from './analyst-page/analyst-page';
import { ApplicationForm } from './application-form/application-form';
import { signedIn } from './auth.guard';
import { LoginPage } from './login-page/login-page';
import { AccountsPage } from './accounts-page/accounts-page';

export const routes: Routes = [
  { path: '', component: ApplicationForm },
  { path: 'login', component: LoginPage },
  { path: 'analyst', component: AnalystPage, canActivate: [signedIn] },
  { path: 'accounts', component: AccountsPage, canActivate: [signedIn] },
  { path: '**', redirectTo: '' },
];