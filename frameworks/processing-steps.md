---
name: Pipeline or neural network
kind: architecture
use: Show how something is worked on step by step, from what goes in to what comes out, with the size and cost of each step
words: neural network, network architecture, model architecture, layers, layer by layer, transformer, convolutional, cnn, encoder, decoder, attention, diffusion, deep learning, forward pass, inference, llm inference, training loop, tensors, parameters, processing pipeline, image pipeline, video pipeline, audio, speech to text, render pipeline, compiler, stages, build pipeline, ci pipeline, batch job, where does the time go, how long each step takes, gpu, latency, throughput
rows: Goes in | The steps | Only sometimes, Comes out, What it costs
source: White, from common practice
licence: MIT
---
# <network or pipeline>: <from what to what>
// Real numbers only, all from one run or one version. Say on which machine. A number nobody has measured is a question.
Goes in (1 to 4):
  // What one input is, with its size: "Picture: 3 x 1080 x 1920, 6 MB".
The steps (3 to 9, joined):
  // The way of one input, in the order it runs. Under each name the size of what leaves it. What is the same many times is one box, "Block, 12 times", and its parts stand in it with `inside`.
  <Step, size of what leaves it> -> <Next step>
  // A way past some steps is an arrow of its own, with what it carries.
Comes out (1 to 3):
  // With its size, and who uses it.
Only sometimes (optional):
  // What runs only in training, the first time or when something is missing, and when that is. Its arrow to a step is dotted: ..>
What it costs (1+):
  // A row for each step that counts, the dearest first, and all of it last. One more column for memory, size or money, if it is known.
  | <Step> | Time |
<Input> -> <First step>
<Last step> -> <Output>
