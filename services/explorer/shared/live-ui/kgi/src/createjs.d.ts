declare module '@createjs/core' {
    export class Ticker {
        static get timingMode(): string
        static set timingMode(timingMode: string)

        static get RAF(): string
        static paused: boolean
        static reset(): void
        static addEventListener(type: string, listener: { handleEvent(event: Event): void }): void
    }
}
