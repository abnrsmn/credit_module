import { HttpErrorResponse } from '@angular/common/http';
import { Component, inject, signal } from '@angular/core';
import { NonNullableFormBuilder, ReactiveFormsModule, Validators } from '@angular/forms';
import { ApplicationsService, Created } from '../applications.service';
import { ResultCard } from '../result-card/result-card';

@Component({
  selector: 'app-application-form',
  imports: [ReactiveFormsModule, ResultCard],
  templateUrl: './application-form.html',
  styleUrl: './application-form.scss',
})
export class ApplicationForm {
  private readonly api = inject(ApplicationsService);
  private readonly fb = inject(NonNullableFormBuilder);

  protected readonly sending = signal(false);
  protected readonly result = signal<Created | null>(null);
  protected readonly error = signal('');

  protected readonly fields = [
    { key: 'monthly_income', label: 'Monthly income', min: 1, max: 1e9 },
    { key: 'existing_monthly_debt', label: 'Existing monthly debt', min: 0, max: 1e9 },
    { key: 'utilization', label: 'Credit limit used (%)', min: 0, max: 100 },
    { key: 'late_payments_12m', label: 'Late payments (12 months)', min: 0, max: 255 },
    { key: 'years_employed', label: 'Years employed', min: 0, max: 60 },
    { key: 'principal', label: 'Loan amount', min: 1, max: 1e9 },
    { key: 'term_months', label: 'Term (months)', min: 1, max: 360 },
    { key: 'annual_rate', label: 'Interest per year (%)', min: 0, max: 100 },
    { key: 'collateral', label: 'Collateral value', min: 0, max: 1e9 },
  ] as const;

  protected readonly form = this.fb.group({
    monthly_income: this.number(60000, 1, 1e9),
    existing_monthly_debt: this.number(5000, 0, 1e9),
    utilization: this.number(30, 0, 100),
    late_payments_12m: this.number(0, 0, 255, true),
    years_employed: this.number(5, 0, 60),
    principal: this.number(100000, 1, 1e9),
    term_months: this.number(12, 1, 360, true),
    annual_rate: this.number(18, 0, 100),
    collateral: this.number(0, 0, 1e9),
  });

  private number(value: number, min: number, max: number, whole = false) {
    const rules = [Validators.required, Validators.min(min), Validators.max(max)];
    if (whole) rules.push(Validators.pattern(/^\d+$/));
    return this.fb.control(value, rules);
  }

  submit(): void {
    this.result.set(null);
    this.error.set('');
    if (this.form.invalid) {
      this.form.markAllAsTouched();
      return;
    }
    const value = this.form.getRawValue();
    this.sending.set(true);

    this.api
      .create({
        ...value,
        // People type percentages; the API expects fractions.
        utilization: value.utilization / 100,
        annual_rate: value.annual_rate / 100,
      })
      .subscribe({
        next: (created) => {
          this.result.set(created);
          this.sending.set(false);
        },
        error: (response: HttpErrorResponse) => {
          this.error.set(
            response.status === 400 ? response.error : 'Could not send. Is the API running?',
          );
          this.sending.set(false);
        },
      });
  }
}