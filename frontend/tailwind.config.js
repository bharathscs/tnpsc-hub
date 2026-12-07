/** @type {import('tailwindcss').Config} */
export default {
  darkMode: 'class',
  content: ['./index.html', './src/**/*.{js,jsx}'],
  theme: {
    extend: {
      colors: {
        navy: '#16233f',
        navydark: '#101a30',
        accent: '#f5a623',
        cream: '#faf6ef',
      },
    },
  },
  plugins: [],
}
