export const googleAnalyticsMeasurementId = "G-3K8Z7FNT6R";

// Only the public website and documentation contribute to this GA4 property.
export const googleAnalyticsScript = `
  if (window.location.hostname === "qaspa.tech" || window.location.hostname === "docs.qaspa.tech") {
    window.dataLayer = window.dataLayer || [];
    window.gtag = function () { window.dataLayer.push(arguments); };
    window.gtag("js", new Date());
    window.gtag("config", "${googleAnalyticsMeasurementId}");
    var analyticsScript = document.createElement("script");
    analyticsScript.async = true;
    analyticsScript.src = "https://www.googletagmanager.com/gtag/js?id=${googleAnalyticsMeasurementId}";
    document.head.appendChild(analyticsScript);
  }
`;
