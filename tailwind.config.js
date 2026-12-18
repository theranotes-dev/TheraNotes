/** @type {import('tailwindcss').Config} */
export default {
  content: ['./src/**/*.{html,js,svelte,ts}'],
  theme: {
    extend: {
      // 在這裡擴充我們的主題
      colors: {
        'brand-primary': '#f07171', // 從 LOGO 取樣的溫暖珊瑚粉
        'brand-secondary': '#fecfc2', // 較淺的粉色
        'brand-coral-light': '#ffa69e', // 淺珊瑚色
        'cream': {
          50: '#fffef9',  // 超淺奶油白（卡片背景）
          100: '#faf8f5', // 淺奶油色（主背景）
          200: '#f5f3ed', // 奶油色（次要背景）
          300: '#ede9df', // 中等奶油色
        },
        'warm-gray': {
          100: '#f7f6f3',
          200: '#e8e6e0',
          300: '#d4d1c9',
          400: '#b8b5ad',
          500: '#9a9790',
          600: '#7c7a73',
          700: '#5f5d58',
          800: '#45433f',
          900: '#2d2b28',
        }
      }
    },
  },
  plugins: [],
}