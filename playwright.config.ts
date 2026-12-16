import {defineConfig} from '@playwright/test'

export default defineConfig({
  testDir:'tests',
  use:{
    baseURL:'http://127.0.0.1:1421',
    viewport:{width:890,height:680},
    launchOptions:{executablePath:process.env.CHROMIUM_PATH}
  },
  webServer:{command:'npx vite preview --host 127.0.0.1 --port 1421 --strictPort',url:'http://127.0.0.1:1421'}
})
