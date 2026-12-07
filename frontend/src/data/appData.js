// ---------------- Questions / Mock data ----------------
export const mockTest = {
  id: 'g4-mock1',
  title: 'Group 4 Full Mock 1',
  subtitle: 'Demo set',
  duration: 90 * 60, // seconds
  questions: [
    {
      id: 1, subject: 'Polity',
      text: 'Which Article of the Constitution abolished untouchability?',
      options: ['Article 14', 'Article 17', 'Article 19', 'Article 21'],
      answer: 1,
      explanation: 'Article 17 abolishes untouchability in any form.'
    },
    {
      id: 2, subject: 'Geography',
      text: 'What is the highest peak in Tamil Nadu?',
      options: ['Anamudi', 'Doddabetta', 'Kolli Hills', 'Javadi Hills'],
      answer: 1,
      explanation: 'Doddabetta (2,637 m) is the highest peak in Tamil Nadu.'
    },
    {
      id: 3, subject: 'History',
      text: 'Who is credited as a co-founder of the Indian National Congress in 1885?',
      options: ['A.O. Hume', 'Lord Curzon', 'Subhash Chandra Bose', 'Bal Gangadhar Tilak'],
      answer: 0,
      explanation: 'A.O. Hume founded the INC in 1885 along with Indian leaders.'
    },
    {
      id: 4, subject: 'Tamil',
      text: 'Which of these is one of the Ettuthokai (Eight Anthologies)?',
      options: ['Tirukkural', 'Kalittokai', 'Silappathikaram', 'Manimekalai'],
      answer: 1,
      explanation: 'Kalittokai is one of the Eight Anthologies (Ettuthokai).'
    },
    {
      id: 5, subject: 'Aptitude',
      text: 'What is 20% of 250?',
      options: ['40', '45', '50', '55'],
      answer: 2,
      explanation: '20/100 × 250 = 50.'
    },
    {
      id: 6, subject: 'Aptitude',
      text: 'A 150 m long train crosses a pole in 15 seconds. What is its speed in km/h?',
      options: ['30 km/h', '36 km/h', '40 km/h', '45 km/h'],
      answer: 1,
      explanation: '150 ÷ 15 = 10 m/s. 10 × 18/5 = 36 km/h.'
    },
    {
      id: 7, subject: 'Polity',
      text: 'Which Article provides the Right to Constitutional Remedies?',
      options: ['Article 19', 'Article 21', 'Article 32', 'Article 368'],
      answer: 2,
      explanation: 'Article 32 — Dr. Ambedkar called it the heart and soul of the Constitution.'
    },
    {
      id: 8, subject: 'Geography',
      text: 'Which Indian state has the longest coastline?',
      options: ['Kerala', 'Tamil Nadu', 'Maharashtra', 'Gujarat'],
      answer: 3,
      explanation: 'Gujarat has the longest coastline (about 1,600 km).'
    },
  ]
}

export const resources = [
  { id: 1, type: 'PDF notes', title: 'Indian Polity Notes', meta: '84 pages · Polity', icon: '📄' },
  { id: 2, type: 'Short notes', title: 'Fundamental Rights Short Notes', meta: '6 pages · Polity', icon: '📝' },
  { id: 3, type: 'Video', title: 'Freedom Movement Video', meta: '1 hr 20 min · History', icon: '🎥' },
  { id: 4, type: 'Video', title: 'History of Tamil Nadu', meta: '2 hr 10 min · History', icon: '🎥' },
  { id: 5, type: 'PDF notes', title: 'Tamil Literature Summary', meta: '40 pages · Tamil', icon: '📄' },
  { id: 6, type: 'Short notes', title: 'Sandhi Rules Cheat Sheet', meta: '4 pages · Tamil', icon: '📝' },
  { id: 7, type: 'Formulas', title: 'Aptitude Formula Sheet', meta: '12 pages · Aptitude', icon: '🧮' },
  { id: 8, type: 'Video', title: 'Geography of India', meta: '1 hr 35 min · Geography', icon: '🎥' },
  { id: 9, type: 'Weekly', title: 'Current Affairs Digest', meta: '8 pages · This week', icon: '📰' },
  { id: 10, type: 'Short notes', title: 'Percentages Quick Notes', meta: '3 pages · Aptitude', icon: '📝' },
]

export const practiceSets = [
  { id: 'p1', tag: 'Topic-wise · Polity', title: 'Fundamental Rights', meta: '20 questions · Untimed' },
  { id: 'p2', tag: 'Topic-wise · Geography', title: 'Rivers of India', meta: '15 questions · Untimed' },
  { id: 'p3', tag: 'Topic-wise · Aptitude', title: 'Percentages', meta: '20 questions · Untimed' },
  { id: 'p4', tag: 'Topic-wise · Tamil', title: 'Sandhi', meta: '15 questions · Untimed' },
  { id: 'p5', tag: 'Quick 10', title: 'General Knowledge Quiz', meta: '10 questions · 10 min' },
]

export const repeatedQs = [
  {
    asked: 'Asked 5 times', exam: 'Group 4 · 2024 · Batch 1', subject: 'Polity',
    q: 'Which Article provides the Right to Constitutional Remedies?',
    options: ['A  Article 19', 'B  Article 21', 'C  Article 32', 'D  Article 368'],
    answer: 'Article 32',
    explanation: 'Dr. Ambedkar called Article 32 the heart and soul of the Constitution.'
  },
  {
    asked: 'Asked 4 times', exam: 'Group 2 · 2023 · Batch 2', subject: 'History',
    q: 'Which Governor-General introduced the Subsidiary Alliance?',
    options: ['A  Lord Dalhousie', 'B  Lord Wellesley', 'C  Lord Curzon', 'D  Lord Canning'],
    answer: 'Lord Wellesley',
    explanation: 'He introduced the Subsidiary Alliance system to expand British control in India.'
  },
  {
    asked: 'Asked 6 times', exam: 'VAO · 2023 · Batch 3', subject: 'Aptitude',
    q: 'A sum becomes 3 times itself in 5 years at simple interest. What is the rate of interest?',
    options: ['A  20%', 'B  30%', 'C  40%', 'D  50%'],
    answer: '40%',
    explanation: 'Simple interest is 2P over 5 years, so rate = 2P ÷ (P × 5) = 40%.'
  },
  {
    asked: 'Asked 3 times', exam: 'Group 1 · 2022 · Batch 1', subject: 'Polity',
    q: 'Which Schedule of the Constitution lists the official languages of India?',
    options: ['A  Seventh', 'B  Eighth', 'C  Ninth', 'D  Tenth'],
    answer: 'Eighth',
    explanation: 'The Eighth Schedule lists the 22 scheduled languages.'
  },
]

export const dailyQuestions = [
  {
    id: 'dq1', tag: 'Puzzle',
    q: 'What comes next in the series? 2, 6, 12, 20, 30, ?',
    options: ['36', '40', '42', '44'],
    answer: 2,
  },
  {
    id: 'dq2', tag: 'Aptitude',
    q: 'Two pipes fill a tank in 6 hours and 12 hours. Working together, how long do they take?',
    options: ['3 hours', '4 hours', '5 hours', '6 hours'],
    answer: 1,
  },
  {
    id: 'dq3', tag: 'Logical reasoning',
    q: 'Ravi is taller than Kumar. Kumar is taller than Sam. Who is the shortest?',
    options: ['Ravi', 'Kumar', 'Sam', 'Cannot say'],
    answer: 2,
  },
]

export const scoreTrend = [
  { test: 'T1', score: 48 }, { test: 'T2', score: 52 }, { test: 'T3', score: 50 },
  { test: 'T4', score: 57 }, { test: 'T5', score: 60 }, { test: 'T6', score: 58 },
  { test: 'T7', score: 64 }, { test: 'T8', score: 68 },
]

export const subjectAccuracy = [
  { subject: 'Polity', acc: 78 }, { subject: 'History', acc: 65 },
  { subject: 'Geography', acc: 57 }, { subject: 'Tamil', acc: 82 },
  { subject: 'Aptitude', acc: 61 },
]

export const recentTests = [
  { name: 'Group 4 Full Mock 1', date: '12 Jan', score: '75%', acc: '86%', time: '42 min' },
  { name: 'Group 2 Prelims Mock', date: '08 Jan', score: '62%', acc: '70%', time: '1 hr 48 min' },
  { name: 'VAO Subject Test', date: '03 Jan', score: '58%', acc: '66%', time: '52 min' },
]
