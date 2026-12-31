import assert from 'node:assert/strict'
import { test } from 'node:test'
import { parse } from './yaml.mjs'

test('reads maps, lists, text and blocks', () => {
  const text = `# head
name: CI
on:
  push:
jobs:
  one:
    needs: [a, b-c] # why
    if: x == 'true'
    quoted: 'it''s # text'
    steps:
      - uses: a/b@c # v1
        with:
          deep: "yes"

      # between
      - run: |
          for x in 1; do
            echo "$x" # kept
          done

  two:
    needs:
      - a
      - b
`
  assert.deepEqual(parse(text), {
    name: 'CI',
    on: { push: '' },
    jobs: {
      one: {
        needs: ['a', 'b-c'], if: "x == 'true'", quoted: "it's # text",
        steps: [
          { uses: 'a/b@c', with: { deep: 'yes' } },
          { run: 'for x in 1; do\n  echo "$x" # kept\ndone\n' },
        ],
      },
      two: { needs: ['a', 'b'] },
    },
  })
})

for (const text of ['a: &x 1', 'a: *x', 'a: { b: 1 }', 'a: >\n  b', 'a: 1\na: 2', 'a: 1\n  b: 2', 'plain', 'a:\n  - b\n  c: 1']) {
  test(`refuses ${JSON.stringify(text)}`, () => assert.throws(() => parse(text)))
}
