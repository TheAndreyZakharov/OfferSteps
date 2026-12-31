import { invoke } from '@tauri-apps/api/core'
import './style.css'

const status = document.querySelector('#status')!
invoke<number>('count_applications').then(count => {
  status.textContent = 'Вакансии · ' + count
}).catch(() => {
  status.textContent = 'Не удалось открыть локальную базу данных'
})
