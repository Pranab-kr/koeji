export type Platform = 'windows' | 'linux'

type BrowserInfo = {
  userAgent?: string
  platform?: string
  userAgentData?: { platform?: string; mobile?: boolean }
}

export function detectPlatform(
  browser: BrowserInfo | undefined = globalThis.navigator,
): Platform | null {
  if (!browser) return null

  const { userAgent = '', platform = '', userAgentData: hints } = browser
  // Android reports Linux, ChromeOS can expose a Linux platform, and Node has a navigator.
  if (
    hints?.mobile ||
    /Android|Mobile|iPhone|iPad|iPod|CrOS|Chrome OS|Windows Phone|Node\.js/i.test(
      `${userAgent} ${platform}`,
    )
  ) {
    return null
  }

  if (hints?.platform) {
    switch (hints.platform.toLowerCase()) {
      case 'windows':
        return 'windows'
      case 'linux':
        return 'linux'
      default:
        return null
    }
  }

  if (/\bWindows\b/i.test(userAgent)) return 'windows'
  if (/\bLinux\b/i.test(userAgent)) return 'linux'
  if (/Macintosh|Mac OS X/i.test(userAgent)) return null
  if (/^Win(32|64|dows)\b/i.test(platform)) return 'windows'
  if (/^Linux\b/i.test(platform)) return 'linux'
  return null
}

export const version = 'v0.1.0'
const releases = 'https://github.com/Pranab-kr/koeji/releases'
const assets = `${releases}/download/${version}`
const packageBase = `${assets}/koeji-${version.slice(1)}`

export const downloads = {
  windows: `${packageBase}-windows-x86_64-setup.exe`,
  portable: `${packageBase}-windows-x86_64.zip`,
  linux: `${packageBase}-linux-x86_64.tar.zst`,
  arch: `${packageBase}-8-x86_64.pkg.tar.zst`,
  checksums: `${assets}/SHA256SUMS`,
  release: `${releases}/tag/${version}`,
} as const
