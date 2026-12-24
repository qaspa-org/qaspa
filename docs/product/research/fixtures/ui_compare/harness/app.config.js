module.exports = ({ config }) => ({
  ...config,
  web: { ...config.web, output: process.env.SPIKE_WEB_OUTPUT || 'single' },
});
