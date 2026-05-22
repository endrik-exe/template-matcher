import { readFile } from 'node:fs/promises'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

import test from 'ava'

import { MatchMode, TemplateMatcher, matchImageBuffers, matchImageFiles } from '../index'

const fixturesDir = join(dirname(fileURLToPath(import.meta.url)), 'fixtures')
const sourcePath = join(fixturesDir, 'source.pgm')
const templatePath = join(fixturesDir, 'template.pgm')
const googleSourcePath = join(fixturesDir, 'google.png')
const googleTemplatePath = join(fixturesDir, 'google-nav.png')

test('exports matcher API surface', async (t) => {
  const templateBuffer = await readFile(templatePath)
  const matcher = new TemplateMatcher(false)

  t.is(typeof TemplateMatcher, 'function')
  t.is(typeof MatchMode, 'object')
  t.not(MatchMode.Segmented, undefined)
  t.is(typeof matcher.findOnScreen, 'function')
  t.is(typeof matcher.findStoredOnScreen, 'function')
  t.notThrows(() => matcher.prepareTemplateFromFile(templatePath, { matchMode: MatchMode.Segmented }))
  t.notThrows(() => matcher.prepareTemplateFromBuffer(templateBuffer, { matchMode: MatchMode.Fft }))
})

test('matches fixture buffers', async (t) => {
  const sourceBuffer = await readFile(sourcePath)
  const templateBuffer = await readFile(templatePath)

  const matches = await matchImageBuffers(sourceBuffer, templateBuffer, 0.999, {
    matchMode: MatchMode.Segmented,
  })

  t.true(matches.length > 0)
  t.like(matches[0], { x: 2, y: 3 })
  t.true(matches[0].score > 0.999)
})

test('matches fixture files', async (t) => {
  const matches = await matchImageFiles(sourcePath, templatePath, 0.999, {
    matchMode: MatchMode.Fft,
  })

  t.true(matches.length > 0)
  t.like(matches[0], { x: 2, y: 3 })
  t.true(matches[0].score > 0.999)
})

test('matches google fixture files', async (t) => {
  t.timeout(5 * 60 * 1000)

  const matches = await matchImageFiles(googleSourcePath, googleTemplatePath, 0.8, {
    matchMode: MatchMode.Fft,
  })

  t.true(matches.length > 0)
  t.like(matches[0], { x: 2405, y: 4 })
  t.true(matches[0].score > 0.99)
})

test('rejects invalid precision for raw matching', async (t) => {
  await t.throwsAsync(matchImageFiles(sourcePath, templatePath, 1.1), {
    message: /precision must be between 0.0 and 1.0/i,
  })
})
