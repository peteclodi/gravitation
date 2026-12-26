const bePort = process.env.BE_PORT?.trim();

module.exports = bePort
  ? {
      '/api': {
        target: `http://127.0.0.1:${bePort}`,
        secure: false,
        changeOrigin: true,
      },
    }
  : {};
