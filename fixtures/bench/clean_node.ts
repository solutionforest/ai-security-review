import express from 'express';

const router = express.Router();
const ALLOWED_HOSTS = new Set(['status.example.org']);

function requireAuth(req: express.Request, res: express.Response, next: express.NextFunction) {
  if (!req.headers['x-verified-session']) {
    res.status(401).json({ error: 'unauthorized' });
    return;
  }
  next();
}

router.get('/health/upstream', requireAuth, async (req, res) => {
  const host = String(req.query.host || '');
  if (!ALLOWED_HOSTS.has(host)) {
    res.status(400).json({ error: 'unsupported host' });
    return;
  }
  const response = await fetch(`https://${host}/healthz`);
  res.json({ ok: response.ok });
});

export default router;
