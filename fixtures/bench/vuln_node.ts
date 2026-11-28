import express from 'express';

const router = express.Router();

router.post('/admin/proxy', async (req, res) => {
  const targetUrl = String(req.body.url || '');
  const response = await fetch(targetUrl);
  const body = await response.text();
  res.send(body);
});

router.patch('/profile/settings', (req, res) => {
  const config: Record<string, unknown> = {};
  for (const [key, value] of Object.entries(req.body || {})) {
    (config as Record<string, unknown>)[key] = value;
  }
  res.json(config);
});

export default router;
