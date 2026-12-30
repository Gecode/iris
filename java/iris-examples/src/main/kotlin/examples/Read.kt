package examples

import dev.gecode.iris.Spec
import dev.gecode.iris.kotlin.asLong
import dev.gecode.iris.kotlin.get
import dev.gecode.iris.kotlin.project

private const val SOURCE =
    """
n: 1..
jobs: [n] line {
  m: 0..
  steps: [m] {
    machine: 0..<m
    duration: 0..
  }
  check distinct(steps.machine) "machine used twice"
}
"""

fun main() {
    val spec = Spec.parse(SOURCE, "jobshop.iris")
    val data = spec.read("2\n2 0 4 1 3\n0\n", "jobs.txt")

    println(data["n"].asLong())
    println(data["jobs"][0]["steps"][1]["duration"].asLong())
    println(data["jobs"][1])
    println(data["jobs"].project("steps", "duration"))
}
