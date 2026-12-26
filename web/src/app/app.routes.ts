import { Routes } from '@angular/router';
import { AnalystPage } from './analyst-page/analyst-page';
import { ApplicationForm } from './application-form/application-form';

export const routes: Routes = [
  { path: '', component: ApplicationForm },
  { path: 'analyst', component: AnalystPage },
  { path: '**', redirectTo: '' },
];