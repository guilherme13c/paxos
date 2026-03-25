#!/bin/bash

# Ensure the project is built in release mode for speed
cargo build --release

# Arrays of parameters to test
N_VALUES=(3 10 30 70 100)
F_VALUES=(1 4 14 34 49)
ALPHA_VALUES=(0.0 0.1 1.0)
# TLE_VALUES=(0 10 100 200 400 450 500 800 1000 1200) # in Jiffies
TLE_VALUES=(0); for ((v=1; v<=4000000; v*=2)); do TLE_VALUES+=($v); done

TOTAL_RUNS=$(( ${#N_VALUES[@]} * ${#ALPHA_VALUES[@]} * ${#TLE_VALUES[@]} * 5 ))
COUNTER=0

echo "N,f,alpha,t_le,latency" > results.csv

for i in "${!N_VALUES[@]}"; do
  N="${N_VALUES[$i]}"
  F="${F_VALUES[$i]}"

  for T_LE in "${TLE_VALUES[@]}"; do
    for ALPHA in "${ALPHA_VALUES[@]}"; do
      # Run 5 times for the average
      for RUN in {1..5}; do
        COUNTER=$((COUNTER + 1))
        echo "Running N=$N, f=$F, alpha=$ALPHA, T_LE=$T_LE, Run $COUNTER/$TOTAL_RUNS"

        # Run the executable, grep for LATENCY METRIC tag, and take the first line
        METRIC_LINE=$(./target/release/paxos $N $F $ALPHA $T_LE | grep "\[LATENCY METRIC\]" | head -n 1)

        if [ -n "$METRIC_LINE" ]; then
          # Extract the latency time (everything after the word 'at ')
          LATENCY=$(echo "$METRIC_LINE" | sed -n 's/.*at //p')

          # Write the parsed variables as a comma-separated row
          echo "$N,$F,$ALPHA,$T_LE,$LATENCY" >> results.csv
        else
          # If the simulation finishes without a decision, record it as a TIMEOUT 
          echo "$N,$F,$ALPHA,$T_LE,TIMEOUT" >> results.csv
        fi
      done
    done
  done
done

echo "Experiments complete! Results saved to results.csv"