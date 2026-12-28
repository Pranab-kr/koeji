import assert from 'node:assert/strict'
import test from 'node:test'
import { detectPlatform } from '../src/platform.ts'

test('desktop client hints take priority over legacy platform values', () => {
  assert.equal(
    detectPlatform({ userAgentData: { platform: 'Windows' }, platform: 'Linux' }),
    'windows',
  )
  assert.equal(detectPlatform({ userAgentData: { platform: 'Linux' }, platform: 'Win32' }), 'linux')
  assert.equal(
    detectPlatform({ userAgentData: { platform: 'Chrome OS' }, platform: 'Linux' }),
    null,
  )
})

test('desktop user agents and legacy platform fallback', () => {
  assert.equal(
    detectPlatform({ userAgent: 'Mozilla/5.0 (Windows NT 10.0; Win64; x64)' }),
    'windows',
  )
  assert.equal(detectPlatform({ userAgent: 'Mozilla/5.0 (X11; Linux x86_64)' }), 'linux')
  assert.equal(detectPlatform({ platform: 'Win32' }), 'windows')
  assert.equal(detectPlatform({ platform: 'Linux x86_64' }), 'linux')
})

test('mobile and unsupported operating systems get the platform picker', () => {
  for (const browser of [
    { userAgentData: { platform: 'Linux', mobile: true } },
    { userAgent: 'Mozilla/5.0 (Linux; Android 14; Pixel 7)', platform: 'Linux armv8l' },
    { userAgent: 'Mozilla/5.0 (Windows Phone 10.0)' },
    { userAgent: 'Mozilla/5.0 (X11; CrOS x86_64 14541.0.0)', platform: 'Linux x86_64' },
    { userAgent: 'Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X)' },
    { userAgent: 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)', platform: 'MacIntel' },
    { platform: 'Darwin' },
    {},
  ]) {
    assert.equal(detectPlatform(browser), null, JSON.stringify(browser))
  }
})

test('server rendering never recommends the build host OS', (t) => {
  assert.equal(detectPlatform(), null)
  t.mock.getter(globalThis, 'navigator', () => undefined)
  assert.equal(detectPlatform(), null)
})
