import { CurrencyPipe, DecimalPipe, PercentPipe } from '@angular/common';
import { Component, computed, input } from '@angular/core';
import { Created } from '../applications.service';

@Component({
  selector: 'app-result-card',
  imports: [CurrencyPipe, DecimalPipe, PercentPipe],
  templateUrl: './result-card.html',
  styleUrl: './result-card.scss',
})
export class ResultCard {
  readonly result = input.required<Created>();

  protected readonly headline = computed(() => {
    const headlines = { approve: 'Approved', review: 'Under review', decline: 'Declined' };
    return headlines[this.result().decision];
  });
}