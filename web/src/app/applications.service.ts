import { HttpClient, HttpHeaders } from '@angular/common/http';
import { Injectable, inject } from '@angular/core';

/** Field names match the JSON your axum API expects. */
export interface NewApplication {
  monthly_income: number;
  existing_monthly_debt: number;
  utilization: number;
  late_payments_12m: number;
  years_employed: number;
  principal: number;
  term_months: number;
  annual_rate: number;
  collateral: number;
}

export interface Created {
  id: number;
  installment: number;
  pd: number;
  expected_loss: number;
  grade: string;
  decision: 'approve' | 'review' | 'decline';
  debt_to_income: number;
  terms: { name: string; value: number }[];
}
export interface ApplicationRow {
  id: number;
  principal: number;
  grade: string;
  pd: number;
  outcome: 'approve' | 'decline' | null;
  decided_by: string | null;
  released: boolean;
}
export interface TrialBalance {
  accounts: { account: string; balance: number }[];
  balanced: boolean;
}
export interface PaymentHistory {
  outstanding: number;
  payments: {
    reference: string;
    amount: number;
    interest: number;
    principal: number;
    received_by: string;
  }[];
}

@Injectable({ providedIn: 'root' })
export class ApplicationsService {
  private readonly http = inject(HttpClient);

  create(application: NewApplication) {
    return this.http.post<Created>('/api/applications', application);
  }
  list(token: string) {
    return this.http.get<ApplicationRow[]>('/api/applications', { headers: bearer(token) });
  }

  review(token: string, id: number, outcome: 'approve' | 'decline', reason: string) {
    return this.http.post<void>(
      `/api/applications/${id}/review`,
      { outcome, reason },
      { headers: bearer(token) },
    );
  }
  release(token: string, id: number) {
    return this.http.post<{ loan_id: number }>(`/api/applications/${id}/release`, null, {
      headers: bearer(token),
    });
  }

  schedule(token: string, id: number) {
    return this.http.get<ScheduleRow[]>(`/api/applications/${id}/schedule`, {
      headers: bearer(token),
    });
  }
  accounts(token: string) {
    return this.http.get<TrialBalance>('/api/accounts', { headers: bearer(token) });
  }
  payments(token: string, id: number) {
    return this.http.get<PaymentHistory>(`/api/applications/${id}/payments`, {
      headers: bearer(token),
    });
  }

  pay(token: string, id: number, amount: number, reference: string) {
    return this.http.post<void>(
      `/api/applications/${id}/payments`,
      { amount, reference },
      { headers: bearer(token) },
    );
  }
}
function bearer(token: string) {
  return new HttpHeaders({ Authorization: `Bearer ${token}` });
}

export interface ScheduleRow {
  number: number;
  due_date: string;
  payment: number;
  principal: number;
  interest: number;
  balance: number;
}