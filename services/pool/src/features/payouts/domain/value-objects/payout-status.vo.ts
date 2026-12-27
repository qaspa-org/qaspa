/**
 * Payout Status Value Object
 *
 * Encapsulates payout status and transition rules.
 */

export enum PayoutStatus {
  PENDING = 'PENDING',
  BROADCASTING = 'BROADCASTING',
  CONFIRMED = 'CONFIRMED',
  FAILED = 'FAILED',
  CANCELLED = 'CANCELLED',
}

export class PayoutStatusVO {
  private constructor(private readonly value: PayoutStatus) {}

  static pending(): PayoutStatusVO {
    return new PayoutStatusVO(PayoutStatus.PENDING);
  }

  static broadcasting(): PayoutStatusVO {
    return new PayoutStatusVO(PayoutStatus.BROADCASTING);
  }

  static confirmed(): PayoutStatusVO {
    return new PayoutStatusVO(PayoutStatus.CONFIRMED);
  }

  static failed(): PayoutStatusVO {
    return new PayoutStatusVO(PayoutStatus.FAILED);
  }

  static fromString(status: string): PayoutStatusVO {
    switch (status as PayoutStatus) {
      case PayoutStatus.PENDING:
        return PayoutStatusVO.pending();
      case PayoutStatus.BROADCASTING:
        return PayoutStatusVO.broadcasting();
      case PayoutStatus.CONFIRMED:
        return PayoutStatusVO.confirmed();
      case PayoutStatus.FAILED:
        return PayoutStatusVO.failed();
      case PayoutStatus.CANCELLED:
        return new PayoutStatusVO(PayoutStatus.CANCELLED);
      default:
        throw new Error(`Unknown payout status: ${status}`);
    }
  }

  isPending(): boolean {
    return this.value === PayoutStatus.PENDING;
  }

  isBroadcasting(): boolean {
    return this.value === PayoutStatus.BROADCASTING;
  }

  isConfirmed(): boolean {
    return this.value === PayoutStatus.CONFIRMED;
  }

  isFailed(): boolean {
    return this.value === PayoutStatus.FAILED;
  }

  isRetryable(): boolean {
    return this.value === PayoutStatus.FAILED;
  }

  isFinal(): boolean {
    return this.value === PayoutStatus.CONFIRMED ||
           this.value === PayoutStatus.FAILED ||
           this.value === PayoutStatus.CANCELLED;
  }

  toString(): string {
    return this.value;
  }

  equals(other: PayoutStatusVO): boolean {
    return this.value === other.value;
  }
}
